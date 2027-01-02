"""Report progress and route supervisor replies to concurrently waiting nodes."""

import json
import os
from collections.abc import Mapping
from pathlib import Path
from threading import Condition, Lock
from types import SimpleNamespace
from typing import TextIO

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError, MissingRebuiltInput
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion
from dagnet.cli.constants import CHECK, EVIDENCE, EVIDENCE_CHUNK
from dagnet.cli.main._sized_asset import sized_asset
from dagnet.cli.models import NodePublication, NodeRequest
from dagnet.engine.classes.input_reads import InputReads
from dagnet.engine.classes.node_output import NodeOutput
from dagnet.engine.models import PythonNodeSkipResult
from dagnet.resources.classes.node_process import NodeProcess
from dagnet.resources.exceptions import MemoryLimitExceeded


class NodeReporter:
    def __init__(self, *, report: TextIO | None, project: Path, target: str) -> None:
        self.report = report
        self.project = project
        self.target = target
        self.lock = Lock()
        self.ready = Condition()
        self.replies: dict[str, dict] = {}
        self.reading = False
        self.pipe: TextIO | None = None

    def _write(self, line: dict) -> None:
        if self.report is not None:
            text: str = json.dumps(line, ensure_ascii=True, separators=(",", ":"))
            with self.lock:
                if EVIDENCE in line and len(text) > EVIDENCE_CHUNK:
                    for start in range(0, len(text), EVIDENCE_CHUNK):
                        end: int = start + EVIDENCE_CHUNK
                        self.report.write(("+" if end < len(text) else "=") + text[start:end] + "\n")
                else:
                    self.report.write(text + "\n")
                self.report.flush()

    def report_node(
        self, *, key: str, status: str | None, error: Exception | None = None
    ) -> None:
        line: dict = (
            {"started": key} if status is None else {"finished": key, "status": status}
        )
        if isinstance(error, MemoryLimitExceeded):
            line.update(used_bytes=error.used_bytes, leased_bytes=error.leased_bytes)
        if isinstance(error, MissingRebuiltInput):
            kind, _, name = key.partition(":")
            print(f"{name} fail {error}" if kind == CHECK else f"{name} failed: {error}", flush=True)
        self._write(line)

    def group_inputs(self, *, key: str, proposal: dict) -> dict:
        reply: dict = self._exchange(key=key, action=EVIDENCE, operation="group_inputs", body=proposal)
        pins: object = reply.get("answer")
        if not isinstance(pins, dict) or pins.keys() != proposal.keys():
            raise ArtifactError("The supervisor rejected the group's input bindings")
        return pins

    def evidence(self, *, name: str, operation: str, body: dict) -> object:
        reply: dict = self._exchange(key=f"asset:{name}", action=EVIDENCE, operation=operation, body=body)
        if reply.get("answer") is None:
            raise ArtifactError("The supervisor rejected the result evidence")
        return reply["answer"]

    def _exchange(self, *, key: str, action: str, **fields: object) -> dict:
        self._write({action: key, **fields})
        while True:
            with self.ready:
                if key in self.replies:
                    return self.replies.pop(key)
                if self.reading:
                    self.ready.wait()
                    continue
                if self.pipe is None:
                    self.pipe = os.fdopen(os.dup(0), "r", encoding="utf-8")
                self.reading = True
            try:
                line: str = self.pipe.readline()
                if not line:
                    raise ArtifactError("The supervisor closed the lease channel")
                reply: dict = json.loads(line)
                with self.ready:
                    self.replies[reply["node_key"]] = reply
            finally:
                with self.ready:
                    self.reading = False
                    self.ready.notify_all()

    def execute(
        self,
        *,
        store: BlobStore,
        reads: InputReads,
        job_retry: tuple[int, int] | None,
        version: ArtifactVersion,
        inputs: Mapping[str, ArtifactVersion],
        pinned: bool,
        vars: dict[str, object],
        config_fingerprint: str,
    ) -> ArtifactVersion | PythonNodeSkipResult:
        key: str = f"asset:{version.asset}"
        if version.item is not None:
            key += f"[{version.item}]"
        lease: dict = self._exchange(key=key, action="requested")
        if reason := lease.get("reason"):
            raise ArtifactError(reason)
        run: tuple[str, str, SimpleNamespace] | None = NodeOutput.run.get()
        if run is None:
            raise ArtifactError("Missing run identity for sized asset")
        request: NodeRequest = NodeRequest(
            project=self.project,
            target=self.target,
            run_id=run[0],
            job_retry=job_retry,
            version=version,
            inputs=dict(inputs),
            pinned=pinned,
            vars=vars,
            config_fingerprint=config_fingerprint,
            cpu=lease["cpu"],
            memory=lease["memory"],
            gpu=lease["gpu"],
            gpu_memory=lease["gpu_memory"],
            extra=lease["extra"],
        )
        process: NodeProcess = NodeProcess(
            cpu=request.cpu, memory=request.memory, env=lease["env"]
        )
        self.report_node(key=key, status=None)
        with store.index.upload_lock(request.owner):
            result: NodePublication | PythonNodeSkipResult = sized_asset(
                request=request, process=process
            )
            reply: dict = self._exchange(
                key=key,
                action="release_skip"
                if isinstance(result, PythonNodeSkipResult)
                else "release",
            )
            if reply.get("released") is not True:
                raise ArtifactError(
                    reply.get("reason")
                    or "The supervisor did not accept the lease release"
                )
            if isinstance(result, PythonNodeSkipResult):
                return result
            reads.accept(requests=result.requests, reusable=result.reusable, inputs=inputs)
            store.commit_manifest(result.manifest)
            if store.manifest(version_prefix(version)) != result.manifest:
                raise ArtifactError(
                    "Published manifest does not match the asset output"
                )
            return version
