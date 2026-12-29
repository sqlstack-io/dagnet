"""Use a delegated cgroup only when the worker can set the requested limits."""

import os
from contextlib import suppress
from pathlib import Path
from uuid import uuid4

from dagnet.resources._helpers.devices import cgroup
from dagnet.resources.constants import UNLIMITED
from dagnet.resources.exceptions import MemoryLimitExceeded


def bind_group(*, pid: int, cpu: int, memory: int) -> Path | None:
    leaf: Path | None = cgroup()
    if leaf is None or leaf == Path("/sys/fs/cgroup"):
        return None
    if not os.access(leaf.parent, os.W_OK):
        return None
    for limit in ("memory.max", "memory.high", "cpu.max", "pids.max"):
        path: Path = leaf / limit
        if path.exists() and path.read_text().split()[0] != UNLIMITED:
            return None
    group: Path = leaf.parent / f"dagnet-{uuid4()}"
    try:
        group.mkdir()
    except OSError:
        return None
    try:
        if cpu:
            (group / "cpu.max").write_text(f"{cpu * 100000} 100000")
        if memory:
            (group / "memory.max").write_text(str(memory))
            (group / "memory.oom.group").write_text("1")
        (group / "cgroup.procs").write_text(str(pid))
    except OSError:
        group.rmdir()
        return None
    return group


def close_group(*, group: Path, memory: int) -> None:
    try:
        with suppress(FileNotFoundError):
            (group / "cgroup.kill").write_text("1")
        if memory:
            events: str = (group / "memory.events").read_text()
            if int(dict(line.split() for line in events.splitlines())["oom_kill"]):
                peak: Path = group / "memory.peak"
                raise MemoryLimitExceeded(
                    used_bytes=int(peak.read_text()) if peak.exists() else memory,
                    leased_bytes=memory,
                )
    finally:
        group.rmdir()
