"""A Python node's identity: what its code is, so a change to it or to a first-party module it reaches marks it changed."""

from __future__ import annotations

from collections.abc import Callable, Mapping
from dataclasses import asdict
from pathlib import Path

from dagnet.python_nodes._helpers.identity_closure import (
    allowed_roots,
    collect_dependencies,
    display_path,
    object_qualname,
    stable_json,
)
from dagnet.python_nodes._helpers.object_source import hash_text
from dagnet.python_nodes.classes.identity_pass import IdentityPass
from dagnet.python_nodes.constants import ACTIVE_IDENTITY_PASS
from dagnet.python_nodes.models import PythonIdentityDependency, PythonNodeIdentity


def python_identity(
    *,
    node_type: str,
    node_name: str,
    function: Callable[..., object],
    project_dir: Path,
    decorator_config: Mapping[str, object],
) -> PythonNodeIdentity:
    """`function`'s identity; a node of `project_dir` reaches only that project's and its Git checkout's files."""

    memo: IdentityPass = ACTIVE_IDENTITY_PASS.get() or IdentityPass()
    roots: tuple[Path, ...] = allowed_roots(project_dir=project_dir)
    source: str = memo.source(function)
    source_path: Path | None = memo.source_path(function)
    source_hash: str = memo.source_hash(function)
    normalized_config: str = stable_json(dict(decorator_config))
    definition_hash: str = hash_text(
        stable_json(
            {
                "decorator_config": normalized_config,
                "source_hash": source_hash,
            }
        )
    )
    dependencies: tuple[PythonIdentityDependency, ...] = collect_dependencies(
        function=function,
        allowed_roots=roots,
        memo=memo,
    )
    dependency_rows: tuple[dict[str, object], ...] = tuple(
        asdict(dependency) for dependency in dependencies
    )
    shown_path: str = display_path(source_path=source_path, roots=roots, memo=memo)
    definition_payload: dict[str, object] = {
        "decorator_config": dict(decorator_config),
        "node_name": node_name,
        "node_type": node_type,
        "object_module": function.__module__,
        "object_qualname": object_qualname(function),
        "source_hash": source_hash,
        "source_path": shown_path,
        "source_text": source,
    }
    metadata_payload: dict[str, object] = {"dependencies": dependency_rows}
    version_hash: str = hash_text(
        stable_json(
            {
                "definition_hash": definition_hash,
                "dependencies": dependency_rows,
            }
        )
    )
    return PythonNodeIdentity(
        node_type=node_type,
        node_name=node_name,
        source_path=shown_path,
        source_hash=source_hash,
        definition_hash=definition_hash,
        version_hash=version_hash,
        dependencies=dependencies,
        definition_json=stable_json(definition_payload),
        metadata_json=stable_json(metadata_payload),
    )
