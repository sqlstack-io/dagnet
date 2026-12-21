"""Run published code with worker-owned configuration, storage and plugins."""

import json
import shutil
import sys
import time
from concurrent.futures import Future, ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Timer

import psutil
from pydantic import TypeAdapter

from dagnet._native import LocalWorker, RemoteWorker
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.resources._helpers.cgroup import task_group
from dagnet.resources.classes.local_pool import LocalPool
from dagnet.resources.constants import MAX_PROCESSES, RENEW_SECONDS
from dagnet.resources.exceptions import ResourceError
from dagnet.resources.main._task_request import task_request
from dagnet.resources.main.launch_task import launch_task
from dagnet.resources.main.local_capacity import local_capacity
from dagnet.resources.models import (
    AssetTask,
    PublishedInvocation,
    Resources,
    WorkerSettings,
)
from dagnet.snapshots.classes.bundle_store import BundleStore
from dagnet.snapshots.main.install_bundle import install_bundle
from dagnet.snapshots.main.prepare_environment import prepare_environment


class WorkerSession:
    def __init__(
        self,
        *,
        project: Path,
        store: BlobStore,
        client: RemoteWorker,
        config: WorkerSettings,
    ) -> None:
        self.pool = LocalPool(project)
        self.bundles = BundleStore(store)
        self.store = store
        self.client = client
        self.config = config
        self.running: dict[Future[None], dict] = {}
        self.deadline: Timer | None = None

    def drain(self, idle: int) -> None:
        with task_group(Resources(cpu=1, memory="1Gi")) as group:
            hard: bool = group is not None or psutil.WINDOWS
        with ThreadPoolExecutor(max_workers=MAX_PROCESSES) as threads:
            try:
                renew: float = time.monotonic() + RENEW_SECONDS
                units: str = self._advertise(hard)
                print(f"Worker connected to pool {self.config.pool}.", file=sys.stderr)
                last_active: float = time.monotonic()
                while not self.pool.cancelled.is_set():
                    if time.monotonic() >= renew:
                        renew = time.monotonic() + RENEW_SECONDS
                        units = self._advertise(hard)
                        if self.pool.cancelled.is_set():
                            break
                    if self.running:
                        self._finish()
                        last_active = time.monotonic()
                    if len(self.running) < MAX_PROCESSES:
                        claim: dict | None = json.loads(self.client.claim())
                        if claim is not None:
                            self.running[
                                threads.submit(self._execute, claim=claim, units=units)
                            ] = claim
                            continue
                    if (
                        not self.running
                        and idle
                        and time.monotonic() - last_active >= idle
                    ):
                        self.client.deregister()
                        return
                    time.sleep(0.25)
                raise ResourceError("Worker lost its heartbeat deadline")
            finally:
                self.pool.cancelled.set()
                if self.deadline is not None:
                    self.deadline.cancel()

    def _advertise(self, hard: bool) -> str:
        units, _ = local_capacity(
            name="worker",
            request=Resources(cpu=1),
            plugins=self.pool.plugins,
            probe_gpu=shutil.which("nvidia-smi") is not None,
        )
        started: float = time.monotonic()
        self.client.heartbeat(
            json.dumps(
                {
                    "worker_id": str(self.config.identity),
                    "pool": self.config.pool,
                    "units": json.loads(units),
                    "environment": {
                        "image": self.config.model_dump(mode="json")["image_bundle"]
                    }
                    if self.config.image_bundle
                    else "uv",
                    "enforcement": "hard" if hard else "watchdog",
                }
            )
        )
        if self.deadline is not None:
            self.deadline.cancel()
        self.deadline = Timer(
            started + 2 * RENEW_SECONDS - time.monotonic(), self.pool.cancelled.set
        )
        self.deadline.start()
        return units

    def _finish(self) -> None:
        for future, claim in list(self.running.items()):
            if not future.done():
                continue
            error: BaseException | None = future.exception()
            if error is not None:
                print(f"Task {claim['task_id']} failed: {error}", file=sys.stderr)
            self.client.finish(
                json.dumps(
                    {"claim": claim, "outcome": "failed" if error else "succeeded"}
                )
            )
            del self.running[future]
            return

    def _execute(self, *, claim: dict, units: str) -> None:
        invocation: PublishedInvocation = TypeAdapter(
            PublishedInvocation
        ).validate_python(claim.get("invocation"))
        if (
            claim["worker_id"] != str(self.config.identity)
            or invocation.version.asset != claim["node"]
        ):
            raise ResourceError("Claim does not match worker or asset")
        request: dict = task_request(name=claim["node"], request=invocation.resources)
        grants: str = json.dumps(claim["grants"])
        binding: dict[str, str] = LocalWorker.bind_claim(
            units, json.dumps(request), grants
        )
        if (
            self.config.image_bundle is not None
            and self.config.image_bundle != invocation.bundle
        ):
            raise ResourceError(
                "Published code or environment differs from worker image"
            )
        with TemporaryDirectory() as scratch:
            project: Path = install_bundle(
                source=self.bundles.fetch(invocation.bundle),
                expected=invocation.bundle,
                store=Path(scratch),
                location=invocation.location,
                snapshot=invocation.snapshot,
            )
            self._run(
                invocation=invocation,
                project=project,
                units=units,
                grants=grants,
                binding=binding,
            )

    def _run(
        self,
        *,
        invocation: PublishedInvocation,
        project: Path,
        units: str,
        grants: str,
        binding: dict[str, str],
    ) -> None:
        interpreter: Path = (
            Path(sys.executable)
            if self.config.image_bundle is not None
            else prepare_environment(
                project=project, cache=self.store.cache, bundle=invocation.bundle
            )
        )
        task: AssetTask = AssetTask(
            project=project / "project.py",
            uri=self.store.uri,
            database=self.store.index.database,
            cache=self.store.cache,
            key=None,
            version=invocation.version,
            inputs=invocation.inputs,
            parameters=invocation.parameters,
            resources=invocation.resources,
        )
        with self.pool.bind(
            task=task, units=units, grants=grants, binding=binding
        ) as bound:
            launch_task(task=task, pool=self.pool, bound=bound, interpreter=interpreter)
