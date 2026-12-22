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
    with redirect_stdout(sys.stderr):
        providers: tuple[DiscoveredProvider, ...] = project_providers(
            args.project.parent
        )
        plan: AssetPlan = AssetPlan(
            node_functions(args.project.parent),
            select=" ".join(args.select),
            exclude=" ".join(args.exclude),
            no_audits=args.no_audits,
            target=args.target,
            targets=set(args.config["targets"]),
            checks_only=args.command == CHECK,
        )
    return plan, providers
