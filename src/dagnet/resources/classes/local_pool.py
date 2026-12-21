"""Share one worker and one set of CPU IDs across the graph's isolated processes."""

import time
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path
from threading import Condition, Event, Lock

import psutil

from dagnet._native import LocalWorker
from dagnet.resources.classes.worker_plugins import WorkerPlugins
from dagnet.resources.exceptions import ResourceError
from dagnet.resources.main.local_capacity import local_capacity
from dagnet.resources.models import AssetTask


class LocalPool:
    def __init__(self, project: Path) -> None:
        self.plugins = WorkerPlugins(project.with_name("worker.toml"))
        self.cancelled: Event = Event()
        self.admission: Lock = Lock()
        self.capacity: Condition = Condition()
        self.active: set[int] = set()
        self.worker: LocalWorker | None = None

    @contextmanager
    def lease(
        self, *, task: AssetTask, hard: bool
    ) -> Iterator[tuple[LocalWorker, dict[str, str], list[int]]]:
        name: str = task.version.asset
        with self.admission, self.capacity:
            if self.cancelled.is_set():
                raise ResourceError(f"Cancelled {name}")
            units, request = local_capacity(
                name=name, request=task.resources, plugins=self.plugins
            )
            if not self.active:
                self.worker = LocalWorker(str(task.database))
            worker: LocalWorker = self.worker
            worker.enqueue(request, units, hard)
            deadline: float = time.monotonic() + 30
            while (binding := worker.reserve(name)) is None:
                if self.cancelled.is_set() or time.monotonic() >= deadline:
                    raise ResourceError(f"Placement stopped for {name}")
                self.capacity.wait(timeout=0.5)
                if task.resources.devices():
                    units, _ = local_capacity(
                        name=name, request=task.resources, plugins=self.plugins
                    )
                    worker.renew(units)
            process: psutil.Process = psutil.Process()
            allowed: list[int] = (
                process.cpu_affinity()
                if hasattr(process, "cpu_affinity")
                else list(range(psutil.cpu_count() or 1))
            )
            cpus: list[int] = sorted(set(allowed) - self.active)[
                : task.resources.cpu or 1
            ]
            self.active.update(cpus)
        succeeded: bool = False
        try:
            if self.cancelled.is_set() or len(cpus) != (task.resources.cpu or 1):
                raise ResourceError(f"Placement stopped for {name}")
            with self.plugins.bind(
                units=units, grants=worker.grants(name), environment=binding
            ) as environment:
                yield worker, environment, cpus
            succeeded = True
        finally:
            with self.capacity:
                self.active.difference_update(cpus)
                worker.finish(name, succeeded)
                self.capacity.notify_all()
