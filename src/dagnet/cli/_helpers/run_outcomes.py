"""Finish a command run with the outcomes reported to the user."""

from dagnet.engine.classes.asset_build import AssetBuild
from dagnet.runtime.observability.classes.run_lifecycle import RunLifecycle


def record_outcomes(
    *, lifecycle: RunLifecycle, build: AssetBuild, checks: dict[str, dict[str, object]]
) -> None:
    for _ in build.results:
        lifecycle.record_pass()
    for _ in build.failures:
        lifecycle.record_failure()
    for _ in build.skipped:
        lifecycle.record_skip()
    for result in checks.values():
        {
            "fail": lifecycle.record_failure,
            "warn": lifecycle.record_warning,
            "pass": lifecycle.record_pass,
            "skipped": lifecycle.record_skip,
        }[result["status"]]()
    lifecycle.completed()
