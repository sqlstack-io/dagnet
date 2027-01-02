"""Describe nodes, dependencies and their source files for the terminal and location."""

import inspect
from dataclasses import asdict
from pathlib import Path
from types import SimpleNamespace

from dagnet.engine.classes.asset_identities import AssetIdentities
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.python_nodes.main.identity_pass import identity_pass
from dagnet.python_nodes.main.python_identity import python_identity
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
            node["severity"] = str(definition.severity)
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
            if definition.for_each is not None:
                node["runtime_producer"] = f"asset:{definition.for_each}"
            if name in plan.resources and name not in plan.off_target:
                node["resources"] = plan.resources[name]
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


def node_sources(*, plan: AssetPlan, nodes: list[dict], root: Path) -> dict:
    """Set each node's `source_hash` to its code's identity; return each file's text once, with universal newlines as Python numbers lines, and each node's lines in it."""
    files: dict[str, str] = {}
    with identity_pass():
        for node in nodes:
            path: str = node["path"]
            if path not in files:
                data: bytes = (root / path).read_bytes()
                files[path] = data.decode("utf-8", errors="replace").replace("\r\n", "\n").replace("\r", "\n")
            name: str = node["name"]
            settings: dict = {}
            if name in plan.assets:
                asset: AssetDefinition = plan.assets[name]
                settings = AssetIdentities.settings(definition=asset, parents=plan.parents[name])
                node["cache"] = asset.cache
            node["source_hash"] = python_identity(
                node_type=node["kind"],
                node_name=name,
                function=plan.functions[name],
                project_dir=root,
                decorator_config=settings,
            ).version_hash
    return {
        "files": files,
        "nodes": {node["id"]: _lines(plan=plan, node=node) for node in nodes},
    }


def _lines(*, plan: AssetPlan, node: dict) -> dict:
    """Where the node's function sits in its file, from its decorator to its last line."""
    lines, start = inspect.getsourcelines(inspect.unwrap(plan.functions[node["name"]]))
    return {"path": node["path"], "line": start, "end_line": start + len(lines) - 1}
