"""Discover the selected asset graph and providers without running them."""

import sys
from contextlib import redirect_stdout
from types import SimpleNamespace

from dagnet.cli._helpers.discovery import node_functions, project_providers
from dagnet.cli.constants import CHECK
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.provider.models import DiscoveredProvider


def discover_plan(
    args: SimpleNamespace,
) -> tuple[AssetPlan, tuple[DiscoveredProvider, ...]]:
    claim: dict | None = getattr(args, "claim", None)
    claimed: list[str] | None = None if claim is None else list(claim["selection"])
    with redirect_stdout(sys.stderr):
        providers: tuple[DiscoveredProvider, ...] = project_providers(
            args.project.parent
        )
        plan: AssetPlan = AssetPlan(
            node_functions(args.project.parent),
            select=" ".join(args.select if claimed is None else claimed),
            exclude="" if claimed is not None else " ".join(args.exclude),
            job_nodes=(
                *args.job_nodes,
                args.job_retries,
                args.reuse_jobs if claim is None else set(),
            ),
            only=None if claimed is None else {key.split(":", 1)[1] for key in claimed},
            no_audits=args.no_audits,
            target=args.target,
            targets=set(args.config["targets"]),
            resources=(
                args.config.get("resource_profiles"),
                getattr(args, "resources", []) if claim is None else [],
                args.job_resources if claim is None else {},
            ),
            checks_only=args.command == CHECK,
        )
    if claim is not None and claim.get("settings", {}).get("reuse"):
        plan.reuse.update(dict.fromkeys(plan.order, "job"))
    manual: bool = claim.get("reuse", False) if claim is not None else args.reuse
    if manual:
        plan.reuse.update(dict.fromkeys(plan.order, "--reuse"))
    return plan, providers
