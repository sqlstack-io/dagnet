"""Describe nodes and dependencies for the terminal and location."""

import inspect
from dataclasses import asdict
from pathlib import Path
from types import SimpleNamespace

from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.python_nodes.models import AssetDefinition, CheckDefinition


def dag_document(*, args: SimpleNamespace, plan: AssetPlan) -> dict:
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
    return {
        "version": 1,
        "project_name": args.config.get("name", root.name),
        "nodes": nodes,
        "edges": edges,
        "checks": checks,
    }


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
