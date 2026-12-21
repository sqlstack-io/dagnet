"""One local execution slot per project, held until the task tree exits."""

import json
from collections.abc import Iterator
from contextlib import contextmanager

from filelock import FileLock

from dagnet._native import LocalWorker
from dagnet.resources.constants import CPU, WHOLE
from dagnet.resources.main.local_capacity import local_capacity
from dagnet.resources.models import AssetTask


@contextmanager
def local_lease(
    *, task: AssetTask, hard: bool
) -> Iterator[tuple[LocalWorker, dict[str, str]]]:
    cores, memory = local_capacity(name=task.version.asset, request=task.resources)
    units: list[dict] = [
        {
            "unit_id": CPU,
            "kind": CPU,
            "capacity_micros": cores * WHOLE,
            "divisible": False,
            "memory_bytes": memory,
            "attributes": {},
        }
    ]
    request: dict = {
        "node": task.version.asset,
        "resources": {
            CPU: {
                "amount_micros": (task.resources.cpu or 1) * WHOLE,
                "memory_bytes": task.resources.memory_bytes(),
                "attributes": {},
            }
        },
    }
    with FileLock(task.database.with_suffix(".worker.lock")):
        worker: LocalWorker = LocalWorker(
            str(task.database), json.dumps(units), hard, False
        )
        environment: dict[str, str] = worker.reserve(json.dumps(request))
        succeeded: bool = False
        try:
            yield worker, environment
            succeeded = True
        finally:
            worker.finish(succeeded)
