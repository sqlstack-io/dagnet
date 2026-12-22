"""Describe the discovered graph without setting up providers or running nodes."""

import json
import sys
from contextlib import redirect_stdout
from types import SimpleNamespace

from dagnet.artifacts.exceptions import ArtifactError
from dagnet.cli._helpers.dag_document import dag_document
from dagnet.cli.main._debug import _settings
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.provider.models import DiscoveredProvider


def render_dag(
    *, args: SimpleNamespace, plan: AssetPlan, providers: tuple[DiscoveredProvider, ...]
) -> int:
    _validate_providers(providers=providers, allow_missing=args.allow_missing_secrets)
    graph: dict = dag_document(args=args, plan=plan)
    if args.json:
        print(json.dumps(graph, indent=2))
    print(
        f"DAG ready ({len(graph['nodes'])} nodes, {len(graph['edges'])} edges, {len(graph['checks'])} checks)",
        file=sys.stderr if args.json else sys.stdout,
    )
    return 0


def _validate_providers(
    *, providers: tuple[DiscoveredProvider, ...], allow_missing: bool
) -> None:
    with redirect_stdout(sys.stderr):
        missing: list[str] = []
        for provider in providers:
            missing.extend(name for name, present in _settings(provider) if not present)
    if missing and not allow_missing:
        raise ArtifactError(f"Missing provider settings: {', '.join(missing)}")
