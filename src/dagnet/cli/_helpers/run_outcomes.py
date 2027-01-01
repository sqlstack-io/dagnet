"""Finish a command run with the outcomes reported to the user."""

import json
import os
import sys
from collections.abc import Iterator
from contextlib import contextmanager
from time import monotonic
from types import SimpleNamespace
from typing import TextIO

from dagnet.cli._helpers.discover_plan import discover_plan
from dagnet.cli.constants import (
    OUTSIDE_INPUT,
    UNKNOWN_UNTIL_RUN,
    UPSTREAM_OUTCOMES,
    UPSTREAM_VERDICTS,
)
from dagnet.engine.classes.asset_build import AssetBuild
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.provider.models import DiscoveredProvider
from dagnet.runtime.observability.classes.run_lifecycle import RunLifecycle


def print_plan(
    *, plan: AssetPlan, requests: dict[str, dict[str, object]], as_json: bool
) -> None:
    keys: list[str] = plan.order + plan.check_order
    skipped: dict[str, str] = {
        k: plan.off_target[k] for k in keys if k in plan.off_target
    }
    for key, reason in skipped.items():
        print(f"{key}: {reason}", file=sys.stderr)
    selected: set[str] = set(plan.order) - skipped.keys()
    inputs: dict = {}
    for key in keys:
        if key not in skipped and plan.parents[key]:
            inputs[key] = {
                p: "selected" if p in selected else OUTSIDE_INPUT
                for p in plan.parents[key]
            }
    reuse: dict = {}
    for key in plan.order:
        if key in skipped:
            continue
        allowed: bool = plan.assets[key].cache
        requested: bool = allowed and key in plan.reuse
        reuse[key] = {
            "outcome": UNKNOWN_UNTIL_RUN if requested else "build",
            "reason": "Check at run start"
            if requested
            else ("Reuse not requested" if allowed else "Asset does not allow reuse"),
            "unknown_until_run": [
                "actual_reads",
                "worker_environment",
                "artifact_availability",
                "future_outputs",
            ],
        }
    if as_json:
        print(
            json.dumps(
                {
                    "assets": plan.order,
                    "checks": plan.check_order,
                    "inputs": inputs,
                    "reuse": reuse,
                    **({"resources": requests} if requests else {}),
                    **(
                        {"resource_overrides": plan.resource_overrides}
                        if plan.resource_overrides
                        else {}
                    ),
                    "skipped": skipped,
                }
            )
        )
    else:
        for key in keys:
            print(f"{key}  {json.dumps(requests[key])}" if key in requests else key)
            for parent, binding in inputs.get(key, {}).items():
                if binding == OUTSIDE_INPUT:
                    print(
                        f"{key}: {parent} is outside the selection. Its version is checked at run start.",
                        file=sys.stderr,
                    )
            if key in reuse and reuse[key]["outcome"] == UNKNOWN_UNTIL_RUN:
                print(f"{key}: Reuse unknown until run.", file=sys.stderr)
            if change := plan.resource_overrides.get(key):
                print(
                    f"  {json.dumps(change['before'])} -> {json.dumps(change['after'])}"
                )
                for outcome in ("applied", "skipped"):
                    for item in change[outcome]:
                        print(f"  {outcome} {item['value']}: {item['reason']}")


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


@contextmanager
def reported_step(*, report: TextIO | None, step: str) -> Iterator[None]:
    """Tell the supervisor a preparation step's start, and once it is done how long it took; a step that fails tells no end."""
    if report is None:
        yield
        return
    report.write(json.dumps({"step_started": step}) + "\n")
    report.flush()
    began: float = monotonic()
    yield
    report.write(
        json.dumps({"step": step, "ms": round((monotonic() - began) * 1000)}) + "\n"
    )
    report.flush()


def reported_plan(
    *, args: SimpleNamespace
) -> tuple[AssetPlan, tuple[DiscoveredProvider, ...]]:
    """`discover_plan(args)`, told as the `planned` step when the run reports."""
    with reported_step(report=getattr(args, "report", None), step="planned"):
        return discover_plan(args)


def run_process_report() -> TextIO:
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
