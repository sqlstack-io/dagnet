"""Bound local capacity by both CPU affinity and inherited container limits."""

import json
import os
from pathlib import Path

import psutil

from dagnet._native import LocalWorker
from dagnet.resources._helpers.cgroup import current_group
from dagnet.resources._helpers.mps import mps_shares
from dagnet.resources.classes.worker_plugins import WorkerPlugins
from dagnet.resources.constants import CPU, GPU, SIZE_UNITS, UNLIMITED, WHOLE
from dagnet.resources.exceptions import ResourceError
from dagnet.resources.models import Resources


def local_capacity(
    *, name: str, request: Resources, plugins: WorkerPlugins
) -> tuple[str, str]:
    cores, memory = _cpu_capacity()
    shares: int | None = mps_shares(plugins.settings.nvidia) if request.gpu else None
    return _inventory(
        name=name,
        request=request,
        cores=cores,
        memory=memory,
        shares=shares,
        plugins=plugins,
    )


def _cpu_capacity() -> tuple[int, int]:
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
    return cores, memory


def _inventory(
    *,
    name: str,
    request: Resources,
    cores: int,
    memory: int,
    shares: int | None,
    plugins: WorkerPlugins,
) -> tuple[str, str]:
    if (request.cpu or 1) > cores or request.memory_bytes() > memory:
        raise ResourceError(
            f"Cannot place {name}: available {cores} CPUs, {memory} bytes; requested {request}"
        )
    units: list[dict] = [
        {
            "unit_id": CPU,
            "kind": CPU,
            "capacity_micros": cores * WHOLE,
            "divisible": False,
            "memory_bytes": memory,
            "attributes": plugins.settings.labels,
        },
        *plugins.probe(),
    ]
    payload: dict = {
        "node": name,
        "resources": {
            CPU: {
                "amount_micros": (request.cpu or 1) * WHOLE,
                "memory_bytes": request.memory_bytes(),
                "attributes": {},
            }
        },
    }
    amounts: dict[str, float] = dict(request.extra)
    if request.gpu is not None:
        amounts[GPU] = request.gpu
    for kind, amount_requested in amounts.items():
        micros: int = round(amount_requested * WHOLE)
        if micros <= 0 or micros / WHOLE != amount_requested:
            raise ResourceError(
                f"Cannot represent {kind} amount for {name}: {amount_requested}"
            )
        payload["resources"][kind] = {
            "amount_micros": micros,
            "memory_bytes": 0,
            "attributes": {},
        }
    if request.gpu_memory:
        size: str = request.gpu_memory
        payload["resources"][GPU]["memory_bytes"] = (
            int(size[:-2]) * SIZE_UNITS[size[-2:]]
        )
    for key, values in request.selector.items():
        device, _, attribute = key.partition(".")
        payload["resources"][device]["attributes"][attribute] = values
    encoded: str = json.dumps(payload)
    try:
        return LocalWorker.inventory(
            json.dumps(units), encoded, request.gpu is not None, shares
        ), encoded
    except OSError as error:
        raise ResourceError(
            f"Cannot probe local devices for {name}: {error}"
        ) from error
