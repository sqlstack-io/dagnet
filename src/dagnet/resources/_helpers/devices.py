"""Read host capacity without assuming an NVIDIA driver is installed."""

import csv
import os
import subprocess
from pathlib import Path

import psutil

from dagnet.resources.constants import DRIVER_NOT_LOADED, GPU_PREFIX, UNLIMITED
from dagnet.resources.models import ResourceUnit


def cgroup() -> Path | None:
    if psutil.LINUX:
        root: Path = Path("/sys/fs/cgroup")
        for line in Path("/proc/self/cgroup").read_text().splitlines():
            if line.startswith("0::/"):
                group: Path = (root / line[4:]).resolve()
                return group if group.is_relative_to(root) and group.is_dir() else root
    return None


def cpu() -> ResourceUnit:
    process: psutil.Process = psutil.Process()
    cores: int = (
        len(process.cpu_affinity())
        if hasattr(process, "cpu_affinity")
        else os.cpu_count() or 1
    )
    total: int = psutil.virtual_memory().total
    free: int = psutil.virtual_memory().available
    if group := cgroup():
        for directory in (group, *group.parents):
            limit: Path = directory / "memory.max"
            if limit.exists() and (value := limit.read_text().strip()) != UNLIMITED:
                total = min(total, int(value))
                used: int = int((directory / "memory.current").read_text())
                free = min(free, max(0, int(value) - used))
            quota: Path = directory / "cpu.max"
            if quota.exists():
                amount, period = quota.read_text().split()
                if amount != UNLIMITED:
                    cores = min(cores, max(1, int(amount) // int(period)))
            if directory == Path("/sys/fs/cgroup"):
                break
    return ResourceUnit(
        unit_id="cpu",
        kind="cpu",
        total_capacity=cores,
        memory_bytes=total,
        live_free_bytes=free,
    )


def nvidia() -> list[ResourceUnit]:
    try:
        result: subprocess.CompletedProcess[str] = subprocess.run(
            [
                "nvidia-smi",
                "--query-gpu=index,uuid,name,memory.total,memory.free",
                "--format=csv,noheader,nounits",
            ],
            capture_output=True,
            text=True,
            timeout=5,
            check=False,
        )
    except FileNotFoundError:
        return []
    if result.returncode == DRIVER_NOT_LOADED:
        return []
    result.check_returncode()
    mask: str | None = os.environ.get("CUDA_VISIBLE_DEVICES")
    rows: list[list[str]] = list(
        csv.reader(result.stdout.splitlines(), skipinitialspace=True)
    )
    if mask is not None:
        visible: list[list[str]] = []
        for token in mask.split(","):
            value: str = token.strip()
            matches: list[list[str]] = [
                row
                for row in rows
                if row[0] == value
                or (
                    value.startswith(GPU_PREFIX)
                    and len(value) > len(GPU_PREFIX)
                    and row[1].startswith(value)
                )
            ]
            if len(matches) != 1 or matches[0] in visible:
                break
            visible.append(matches[0])
        rows = visible
    units: list[ResourceUnit] = []
    for _, device, model, total, free in rows:
        units.append(
            ResourceUnit(
                unit_id=device,
                kind="gpu",
                attributes={"model": model},
                memory_bytes=int(total) * 2**20,
                live_free_bytes=int(free) * 2**20,
            )
        )
    return units
