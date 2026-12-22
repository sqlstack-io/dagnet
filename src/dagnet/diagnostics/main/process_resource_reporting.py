"""Non-degrading debug process resource reporting."""

from __future__ import annotations

from collections.abc import Callable, Iterator
from contextlib import contextmanager

from dagnet.diagnostics.classes.process_resource_tracker import ProcessResourceTracker
from dagnet.diagnostics.main._log_process_resources import log_process_resources
from dagnet.diagnostics.models import ProcessResourceUsage


def _start_process_resource_tracking(
    *, enabled: bool, tracker_factory: Callable[[], ProcessResourceTracker] | None
) -> ProcessResourceTracker | None:
    try:
        factory: Callable[[], ProcessResourceTracker] = (
            ProcessResourceTracker if tracker_factory is None else tracker_factory
        )
        return factory() if enabled else None
    except BaseException:
        return None


def _finish_process_resource_tracking(
    *, tracker: ProcessResourceTracker | None, logger_name: str
) -> None:
    if tracker is None:
        return
    try:
        usage: ProcessResourceUsage = tracker.finish()
    except BaseException:
        return
    try:
        log_process_resources(usage=usage, logger_name=logger_name)
    except BaseException:
        return


@contextmanager
def process_resource_reporting(
    *,
    enabled: bool,
    tracker_factory: Callable[[], ProcessResourceTracker] | None = None,
    logger_name: str = "dagnet.process",
) -> Iterator[None]:
    """Report debug process resources without changing the wrapped outcome."""

    tracker: ProcessResourceTracker | None = _start_process_resource_tracking(
        enabled=enabled, tracker_factory=tracker_factory
    )
    try:
        yield
    finally:
        _ = _finish_process_resource_tracking(tracker=tracker, logger_name=logger_name)
