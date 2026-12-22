"""Describe the discovered graph without setting up providers or running nodes."""

import inspect
import json
import sys
from contextlib import redirect_stdout
from dataclasses import asdict
from pathlib import Path
from types import SimpleNamespace

from dagnet.artifacts.exceptions import ArtifactError
from dagnet.cli.main._debug import _settings
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.provider.models import DiscoveredProvider
from dagnet.python_nodes.models import AssetDefinition, CheckDefinition


def render_dag(
    *, args: SimpleNamespace, plan: AssetPlan, providers: tuple[DiscoveredProvider, ...]
) -> int:
    _validate_providers(providers=providers, allow_missing=args.allow_missing_secrets)
    root: Path = args.project.parent
    nodes: list[dict] = []
    checks: list[dict] = []
    edges: list[dict] = []
    for name in plan.order + sorted(plan.check_order):
        definition: AssetDefinition | CheckDefinition = (
            plan.checks[name] if name in plan.checks else plan.assets[name]
        )
        kind: str = "check" if name in plan.checks else "asset"
        node: dict = {
            "id": f"{kind}:{name}",
            "kind": kind,
            "name": name,
            "path": Path(inspect.getfile(plan.functions[name]))
            .relative_to(root)
            .as_posix(),
        }
        for key in ("description", "group", "tags", "meta"):
            if value := getattr(definition, key):
                node[key] = value
        parents: list[str] = [f"asset:{parent}" for parent in plan.parents[name]]
        edges.extend({"from_id": parent, "to_id": node["id"]} for parent in parents)
        if isinstance(definition, CheckDefinition):
            checks.append(
                {
                    **node,
                    "kind": "python_check",
                    "checked_asset_ids": parents,
                    "severity": definition.severity,
                }
            )
        else:
            node.update(_asset_fields(definition))
        node["asset_key"] = [kind, name]
        nodes.append(node)
    edges.sort(key=lambda edge: (edge["from_id"], edge["to_id"]))
    if args.json:
        print(
            json.dumps(
                {
                    "version": 1,
                    "project_name": args.config.get("name", root.name),
                    "nodes": nodes,
                    "edges": edges,
                    "checks": checks,
                },
                indent=2,
            )
        )
    print(
        f"DAG ready ({len(nodes)} nodes, {len(edges)} edges, {len(checks)} checks)",
        file=sys.stderr if args.json else sys.stdout,
    )
    return 0


def _asset_fields(definition: AssetDefinition) -> dict:
    fields: dict = {"materialization_type": "python_asset"}
    if definition.columns:
        columns: list[dict] = []
        for column in definition.columns:
            columns.append(
                {k: v for k, v in asdict(column).items() if v is not None and v != {}}
            )
        fields["columns"] = columns
    if definition.column_lineage:
        lineage: dict = {}
        for key, refs in definition.column_lineage.items():
            lineage[key] = [asdict(ref) for ref in refs]
        fields["column_lineage"] = lineage
    return fields


def _validate_providers(
    *, providers: tuple[DiscoveredProvider, ...], allow_missing: bool
) -> None:
    with redirect_stdout(sys.stderr):
        missing: list[str] = []
        for provider in providers:
            missing.extend(name for name, present in _settings(provider) if not present)
    if missing and not allow_missing:
        raise ArtifactError(f"Missing provider settings: {', '.join(missing)}")
