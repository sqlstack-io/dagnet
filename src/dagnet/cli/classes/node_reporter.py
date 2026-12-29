"""Report progress and route supervisor replies to concurrently waiting nodes."""

import json
import os
from collections.abc import Mapping
from pathlib import Path
from threading import Condition, Lock
from typing import TextIO

from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.models import ArtifactVersion
from dagnet.cli.main._sized_asset import sized_asset
from dagnet.cli.models import NodeRequest
from dagnet.engine.models import PythonNodeSkipResult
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
            with self.lock:
                self.report.write(json.dumps(line) + "\n")
                self.report.flush()

    def report_node(
        self, *, key: str, status: str | None, error: Exception | None = None
    ) -> None:
        line: dict = (
            {"started": key} if status is None else {"finished": key, "status": status}
        )
        if isinstance(error, MemoryLimitExceeded):
            line.update(used_bytes=error.used_bytes, leased_bytes=error.leased_bytes)
        self._write(line)

    def _lease(self, key: str) -> dict:
        self._write({"requested": key})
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
        version: ArtifactVersion,
        inputs: Mapping[str, ArtifactVersion],
        pinned: bool,
        vars: dict[str, object],
        config_fingerprint: str,
    ) -> ArtifactVersion | PythonNodeSkipResult:
        key: str = f"asset:{version.asset}"
        lease: dict = self._lease(key)
        if reason := lease.get("reason"):
            raise ArtifactError(reason)
        self.report_node(key=key, status=None)
        return sized_asset(
            NodeRequest(
                project=self.project,
                target=self.target,
                version=version,
                inputs=dict(inputs),
                pinned=pinned,
                vars=vars,
                config_fingerprint=config_fingerprint,
                cpu=lease["cpu"],
                memory=lease["memory"],
            )
        )
