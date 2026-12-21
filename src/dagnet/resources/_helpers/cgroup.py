"""Resolve a delegated cgroup v2 subtree on Linux."""

from collections.abc import Iterator
from contextlib import contextmanager, suppress
from pathlib import Path
from uuid import uuid4

import psutil

from dagnet.resources.models import Resources


def current_group() -> Path | None:
    if not psutil.LINUX:
        return None
    root: Path = Path("/sys/fs/cgroup")
    for line in Path("/proc/self/cgroup").read_text().splitlines():
        if line.startswith("0::/"):
            group: Path = (root / line[4:]).resolve()
            return group if group.is_relative_to(root) and group.is_dir() else root
    return None


@contextmanager
def task_group(request: Resources) -> Iterator[Path | None]:
    parent: Path | None = current_group()
    if parent is None:
        yield None
        return
    group: Path = parent / f"dgn-{uuid4()}"
    try:
        group.mkdir()
    except OSError:
        yield None
        return
    try:
        try:
            if request.memory:
                (group / "memory.max").write_text(str(request.memory_bytes()))
                (group / "memory.oom.group").write_text("1")
            if request.cpu:
                (group / "cpu.max").write_text(f"{request.cpu * 100000} 100000")
        except OSError:
            yield None
        else:
            yield group
    finally:
        with suppress(FileNotFoundError, PermissionError):
            (group / "cgroup.kill").write_text("1")
        group.rmdir()
