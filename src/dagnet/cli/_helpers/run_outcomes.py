"""Finish a command run with the outcomes reported to the user."""

import json
import os
from typing import TextIO

from dagnet.cli.constants import UPSTREAM_OUTCOMES, UPSTREAM_VERDICTS
from dagnet.engine.classes.asset_build import AssetBuild
from dagnet.runtime.observability.classes.run_lifecycle import RunLifecycle


def record_outcomes(
    *,
    report: TextIO | None,
    lifecycle: RunLifecycle,
    build: AssetBuild,
    checks: dict[str, dict[str, object]],
) -> None:
    outcomes: dict[str, str] = {f"asset:{key}": "success" for key in build.results}
    outcomes.update({f"asset:{key}": "failed" for key in build.failures})
    outcomes.update({f"asset:{key}": "skipped" for key in build.skipped})
    for name, result in checks.items():
        outcomes[f"check:{name}"] = {
            "pass": "success",
            "fail": "failed",
            "warn": "warn",
            "skipped": "skipped",
        }[str(result["status"])]
    for status in outcomes.values():
        {
            "failed": lifecycle.record_failure,
            "warn": lifecycle.record_warning,
            "success": lifecycle.record_pass,
            "skipped": lifecycle.record_skip,
        }[status]()
    lifecycle.completed()
    if report is not None:
        with report:
            json.dump(outcomes, report)


def worker_report() -> TextIO:
    """Reserve stdout for the supervisor before loading any project modules."""
    report: TextIO = os.fdopen(os.dup(1), "w", encoding="utf-8")
    os.dup2(2, 1)
    return report


def upstream_verdicts(claim: dict | None) -> dict[str, str]:
    """How each node of a group member's upstream members ended, by bare key, as the build records a verdict; none outside a group or without a claim."""
    return {
        outcome["node_key"].split(":", 1)[1]: UPSTREAM_VERDICTS[outcome["outcome"]]
        for outcome in (claim or {}).get(UPSTREAM_OUTCOMES, [])
    }
