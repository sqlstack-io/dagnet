"""Run checks after their selected assets have committed."""

from contextlib import ExitStack
from copy import deepcopy

from dagnet._native import redact_diagnostic_text
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.engine.classes.asset_build import AssetBuild
from dagnet.engine.classes.check_context import CheckContext
from dagnet.engine.classes.node_output import NodeOutput
from dagnet.engine.constants import CHECK_FAILURE, CHECK_STATUSES, FAILED_VERDICT
from dagnet.engine.main._invoke_asset import invoke_asset
from dagnet.engine.main.normalize_python_check_return import (
    normalize_python_check_return,
)
from dagnet.engine.main.stops_build import stops_build
from dagnet.engine.models import PythonCheckResult
from dagnet.python_nodes.models import CheckDefinition
from dagnet.python_nodes.types import PythonCheckSeverity, SkipMode
from dagnet.runtime.execution_limits.classes.cancel_scope import CancelScope
from dagnet.runtime.execution_limits.main.running_step_scope import running_step_scope
from dagnet.runtime.observability.classes.resource_attempt_lifecycle import ResourceAttemptLifecycle


def run_checks(build: AssetBuild) -> dict[str, dict[str, object]]:
    results: dict[str, dict[str, object]] = {}
    for key in build.plan.check_order:
        if key in build.plan.off_target:
            results[key] = {"status": "skipped", "message": build.plan.off_target[key]}
            continue
        if skip := build.verdicts.skip_node(key):
            reason, mode, source = skip
            status: str = (
                CHECK_FAILURE
                if source in build.failures
                or build.upstream.get(source) == FAILED_VERDICT
                else "warn"
                if mode == SkipMode.HARD
                else "skipped"
            )
            results[key] = {"status": status, "message": reason}
            continue
        if build.engine.failure_stopped:
            results[key] = {"status": "skipped", "message": "stopped after failure"}
            continue
        if unread := build.unread_upstream(key):
            results[key] = {"status": CHECK_FAILURE, "message": unread}
            continue
        definition: CheckDefinition = build.plan.checks[key]
        build.on_node(key=f"check:{key}", status=None)
        try:
            result: PythonCheckResult = _check(build=build, key=key, definition=definition)
        except Exception as error:
            if stops_build(error):
                raise
            result = PythonCheckResult(
                passed=False,
                message=redact_diagnostic_text(str(error)),
                severity=PythonCheckSeverity.ERROR,
            )
        severity: PythonCheckSeverity = result.severity or definition.severity
        results[key] = {
            "status": "pass"
            if result.passed
            else "warn"
            if severity == PythonCheckSeverity.WARN
            else CHECK_FAILURE,
            "message": result.message,
            "metadata": result.metadata,
        }
        build.on_node(
            key=f"check:{key}", status=CHECK_STATUSES[str(results[key]["status"])]
        )
    return results


def _check(*, build: AssetBuild, key: str, definition: CheckDefinition) -> PythonCheckResult:
    scope: CancelScope = CancelScope(node=key, grace_seconds=NodeOutput.grace.get())
    with (
        NodeOutput.scope(f"check:{key}"),
        ExitStack() as downloads,
        running_step_scope(scope=scope),
        ResourceAttemptLifecycle(
            resource_id=f"check:{key}", resource_kind="check", resource_name=key
        ) as lifecycle,
    ):
        result: PythonCheckResult = normalize_python_check_return(
            result_type=PythonCheckResult,
            error=ArtifactError,
            returned=invoke_asset(
                function=build.plan.functions[key],
                new_context=lambda _: CheckContext(
                    store=build.store,
                    inputs=build.inputs(key),
                    pinned=build.pinned_inputs is not None,
                    vars=deepcopy(build.vars),
                    downloads=downloads,
                ),
                retry=build.plan.retries.get(key),
                scope=scope,
            ),
            default_severity=definition.severity,
        )
        if not result.passed and (result.severity or definition.severity) == PythonCheckSeverity.ERROR:
            lifecycle.failed()
        return result
