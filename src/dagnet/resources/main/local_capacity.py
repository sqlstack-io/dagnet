"""Bound local capacity by both CPU affinity and inherited container limits."""

import os
from pathlib import Path

import psutil

from dagnet.resources._helpers.cgroup import current_group
from dagnet.resources.constants import UNLIMITED
from dagnet.resources.exceptions import ResourceError
from dagnet.resources.models import Resources


def local_capacity(*, name: str, request: Resources) -> tuple[int, int]:
    if request.devices() or request.selector:
        raise ResourceError(f"No matching local device for {name}: {request}")
    process: psutil.Process = psutil.Process()
    cores: int = (
        len(process.cpu_affinity())
        if hasattr(process, "cpu_affinity")
        else os.cpu_count() or 1
    )
    memory: int = psutil.virtual_memory().total
    group: Path | None = current_group()
    if group is not None:
        for directory in (group, *group.parents):
            limit: Path = directory / "memory.max"
            if limit.exists() and (value := limit.read_text().strip()) != UNLIMITED:
                memory = min(memory, int(value))
            quota: Path = directory / "cpu.max"
            if quota.exists():
                amount, period = quota.read_text().split()
                if amount != UNLIMITED:
                    cores = min(cores, max(1, int(amount) // int(period)))
            if directory == Path("/sys/fs/cgroup"):
                break
    if (request.cpu or 1) > cores or request.memory_bytes() > memory:
        raise ResourceError(
            f"Cannot place {name}: available {cores} CPUs, {memory} bytes; requested {request}"
        )
    return cores, memory
