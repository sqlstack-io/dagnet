"""Non-degrading debug process resource reporting."""

from __future__ import annotations

import os
import sys
import time
from collections.abc import Iterator
from contextlib import contextmanager

from dagnet.diagnostics.main._log_process_resources import log_process_resources
from dagnet.diagnostics.models import ProcessResourceUsage


class ProcessResourceTracker:
    def __init__(self) -> None:
        self._start = time.monotonic()
        self._cpu = os.times()

    def finish(self) -> ProcessResourceUsage:
        cpu = os.times()
        rss = None
        if sys.platform in {"linux", "darwin"}:
            import resource

            rss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
            if sys.platform == "linux":
                rss *= 1024
        return ProcessResourceUsage(
            time.monotonic() - self._start,
            cpu.user - self._cpu.user,
            cpu.system - self._cpu.system,
            rss,
        )


def _start_process_resource_tracking(*, enabled: bool) -> ProcessResourceTracker | None:
    try:
        return ProcessResourceTracker() if enabled else None
    except BaseException:
        return None


def _finish_process_resource_tracking(*, tracker: ProcessResourceTracker | None) -> None:
    if tracker is None:
        return
    try:
        usage: ProcessResourceUsage = tracker.finish()
    except BaseException:
        return
    try:
        log_process_resources(usage=usage)
    except BaseException:
        return


@contextmanager
def process_resource_reporting(*, enabled: bool) -> Iterator[None]:
    """Report debug process resources without changing the wrapped outcome."""

    tracker: ProcessResourceTracker | None = _start_process_resource_tracking(enabled=enabled)
    try:
        yield
    finally:
        _ = _finish_process_resource_tracking(tracker=tracker)
