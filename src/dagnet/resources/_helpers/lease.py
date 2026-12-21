"""One local execution slot per project, held until the task tree exits."""

from collections.abc import Iterator
from contextlib import contextmanager

from filelock import FileLock

from dagnet._native import LocalWorker
from dagnet.resources.main.local_capacity import local_capacity
from dagnet.resources.models import AssetTask


@contextmanager
def local_lease(
    *, task: AssetTask, hard: bool
) -> Iterator[tuple[LocalWorker, dict[str, str]]]:
    with FileLock(task.database.with_suffix(".worker.lock")):
        units, request = local_capacity(
            name=task.version.asset, request=task.resources, project=task.project
        )
        worker: LocalWorker = LocalWorker(str(task.database), units, hard)
        environment: dict[str, str] = worker.reserve(request)
        succeeded: bool = False
        try:
            yield worker, environment
            succeeded = True
        finally:
            worker.finish(succeeded)
