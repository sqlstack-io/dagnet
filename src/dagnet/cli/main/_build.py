"""Run the asset graph and report version bindings."""

import json
import sys
from contextlib import redirect_stdout
from types import SimpleNamespace
from uuid import UUID

from uuid6 import uuid7

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.constants import DEFAULT_SNAPSHOT
from dagnet.artifacts.main.config_fingerprint import config_fingerprint
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.cli._helpers.capture import capture_command
from dagnet.cli._helpers.check_report import report_checks
from dagnet.cli._helpers.discovery import project_imports
from dagnet.cli._helpers.run_outcomes import node_reporter, record_outcomes, reported_plan
from dagnet.cli.classes.run_process_output import RunProcessOutput
from dagnet.cli.constants import CHECK, DAG, PLAN
from dagnet.cli.main._dag import render_dag
from dagnet.engine.classes.asset_build import AssetBuild
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.engine.constants import CHECK_FAILURE
from dagnet.engine.main.run_checks import run_checks
from dagnet.provider.classes.session import ProviderSession
from dagnet.provider.main.session import build_provider_session, provider_session_scope
from dagnet.provider.models import DiscoveredProvider
from dagnet.runtime.observability.classes.event_dispatcher import EventDispatcher
from dagnet.runtime.observability.classes.run_lifecycle import RunLifecycle
from dagnet.runtime.observability.main.current_event_dispatcher import (
    current_event_dispatcher,
)
from dagnet.runtime.observability.main.dispatcher_scope import dispatcher_scope
from dagnet.runtime.observability.main.invocation_scope import invocation_scope
from dagnet.runtime.observability.main.run_scope import run_scope
from dagnet.snapshots.exceptions import SnapshotError


def build_assets(args: SimpleNamespace) -> int:
    with project_imports(args.project.parent):
        print(f"Planning assets for {args.target}...", file=sys.stderr)
        plan, providers = reported_plan(args=args)
        if args.command == DAG:
            return render_dag(args=args, plan=plan, providers=providers)
        print(f"Plan complete: {len(plan.order)} assets.", file=sys.stderr)
        if args.command == PLAN:
            for key in plan.order + plan.check_order:
                if key in plan.off_target:
                    print(f"{key}: {plan.off_target[key]}", file=sys.stderr)
            print(
                json.dumps(
                    {
                        "assets": plan.order,
                        "checks": plan.check_order,
                        "skipped": {
                            k: plan.off_target[k]
                            for k in plan.order + plan.check_order
                            if k in plan.off_target
                        },
                    }
                )
                if args.json
                else "\n".join(plan.order + plan.check_order)
            )
            return 0
        claim: dict | None = getattr(args, "claim", None)
        if claim is not None:
            selected: set[str] = {f"asset:{key}" for key in plan.order} | {
                f"check:{key}" for key in plan.check_order
            }
            if (
                selected != set(claim["selection"])
                or args.target != claim["target"]
                or args.job != claim["job_key"]
            ):
                raise SnapshotError("Run process selection does not match the pinned run")
        args.artifact_run_id = uuid7()
        args.artifact_snapshot = (
            DEFAULT_SNAPSHOT
            if claim is None
            else claim["snapshot"] or DEFAULT_SNAPSHOT
        )
        identity_id: str = (
            str(args.artifact_run_id) if claim is None else claim["run_id"]
        )
        with (
            RunProcessOutput.scope(claim is not None),
            invocation_scope(),
            run_scope(identity_id) as identity,
            dispatcher_scope(current_event_dispatcher() or EventDispatcher()),
        ):
            return capture_command(
                project=args.project.parent,
                command=args.command,
                target=args.target,
                identity=identity,
                operation=lambda: _execute(args=args, plan=plan, providers=providers),
            )


def _execute(
    *, args: SimpleNamespace, plan: AssetPlan, providers: tuple[DiscoveredProvider, ...]
) -> int:
    phase: str = "Running checks" if args.command == CHECK else "Building assets"
    print(f"{phase} for {args.target}...", file=sys.stderr)
    store: BlobStore = open_artifact_store(
        project=args.project, target=args.target, config=args.config
    )
    claim: dict = getattr(args, "claim", None) or {}
    pinned: dict[str, str] | None = claim.get("pinned_inputs")
    build: AssetBuild = AssetBuild(
        store=store,
        run_id=UUID(claim["artifact_run_id"])
        if pinned is not None
        else args.artifact_run_id,
        vars=args.vars,
        reuse=not args.no_cache,
        snapshot=args.artifact_snapshot,
        upstream=args.upstream,
        pinned_inputs=pinned,
        on_node=node_reporter(report=args.report),
        config_fingerprint=config_fingerprint(
            config=args.config, target=args.target, root=args.project.parent
        ),
    )
    session: ProviderSession = build_provider_session(
        discovered_providers=providers,
        setup_context=SimpleNamespace(
            target_config=SimpleNamespace(**args.config["targets"][args.target])
        ),
    )
    with (
        redirect_stdout(sys.stderr if args.report is None else sys.stdout),
        session,
        provider_session_scope(session),
        RunLifecycle(
            run_kind=args.command,
            selected_count=len(plan.order) + len(plan.check_order),
            configured_concurrency=args.concurrency,
            worker_count=min(args.concurrency, len(plan.order) + len(plan.check_order)),
        ) as lifecycle,
    ):
        build.build(plan=plan, fail_fast=args.fail_fast, concurrency=args.concurrency)
        checks: dict[str, dict[str, object]] = run_checks(build)
        record_outcomes(
            lifecycle=lifecycle,
            build=build,
            checks=checks,
            report=args.report,
        )
    if args.command == CHECK:
        return report_checks(args=args, checks=checks)
    return _report(build=build, checks=checks, as_json=args.json)


def _report(
    *, build: AssetBuild, checks: dict[str, dict[str, object]], as_json: bool
) -> int:
    outputs: dict[str, dict[str, object]] = {}
    for key, version in build.results.items():
        uri: str = f"{build.store.uri}/{version_prefix(version)}"
        cached: bool = version.run_id != build.run_id
        outputs[key] = {"uri": uri, "cached": cached}
        if not as_json:
            print(f"{key} {'cached' if cached else 'built'} {uri}")
    for name, skipped in build.skipped.items():
        outputs[name] = {
            "status": "skipped",
            "skip_mode": skipped.mode,
            "skip_reason": skipped.reason,
            "metadata": skipped.metadata,
        }
        if not as_json:
            print(f"{name} skipped: {skipped.reason}")
    for name, error in build.failures.items():
        outputs[name] = {"status": "failed", "error_message": error}
        print(f"{name} failed: {error}", file=sys.stderr)
    if as_json:
        print(
            json.dumps(
                {"run_id": str(build.run_id), "assets": outputs, "checks": checks}
            )
        )
    else:
        for name, result in checks.items():
            print(f"{name} {result['status']} {result['message'] or ''}".rstrip())
    if build.failures:
        print("Build failed: Python assets failed.", file=sys.stderr)
        return 1
    if any(result["status"] == CHECK_FAILURE for result in checks.values()):
        print("Build failed: Python checks failed.", file=sys.stderr)
        return 1
    print(f"Build complete: {len(outputs)} assets.", file=sys.stderr)
    return 0
