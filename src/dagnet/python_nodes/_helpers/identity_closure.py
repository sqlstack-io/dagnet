"""The first-party files and modules a Python node reaches, and the stable text its hashes cover."""

from __future__ import annotations

import inspect
import json
import sys
from collections.abc import Callable, Mapping
from dataclasses import asdict
from pathlib import Path
from types import ModuleType
from typing import Any, cast

from dagnet.python_nodes._helpers.object_source import class_anchor
from dagnet.python_nodes.classes.identity_pass import IdentityPass
from dagnet.python_nodes.constants import (
    IGNORED_PATH_PARTS,
    MODULE_DEPENDENCY_KIND,
    MODULE_QUALNAME,
)
from dagnet.python_nodes.models import PythonIdentityDependency


def allowed_roots(*, project_dir: Path) -> tuple[Path, ...]:
    roots: list[Path] = [project_dir.resolve()]
    git_root: Path | None = nearest_git_root(project_dir.resolve())
    if git_root is not None and git_root not in roots:
        roots.append(git_root)
    return tuple(roots)


def nearest_git_root(path: Path) -> Path | None:
    current: Path = path if path.is_dir() else path.parent
    for candidate in (current, *current.parents):
        if (candidate / ".git").exists():
            return candidate.resolve()
    return None


def collect_dependencies(
    *,
    function: Callable[..., object],
    allowed_roots: tuple[Path, ...],
    memo: IdentityPass,
) -> tuple[tuple[PythonIdentityDependency, ...], str]:
    """The reached modules and their stable JSON array, encoding shared modules once per pass."""

    called: set[Path] = called_files(function=function, allowed_roots=allowed_roots, memo=memo)
    cached: dict[Path, tuple[PythonIdentityDependency, str]] = memo.dependencies[allowed_roots]
    rows: list[tuple[PythonIdentityDependency, str]] = []
    path: Path
    for path in sorted(imported_closure(files=called, allowed_roots=allowed_roots, memo=memo)):
        if path not in cached:
            source: str = memo.module_source(path)
            if not source:
                continue
            dependency: PythonIdentityDependency = PythonIdentityDependency(
                kind=MODULE_DEPENDENCY_KIND,
                module="",
                qualname=MODULE_QUALNAME,
                source_path=display_path(source_path=path, roots=allowed_roots, memo=memo),
                source_hash=memo.module_hash(path),
                source_text=source,
            )
            cached[path] = (dependency, stable_json(asdict(dependency)))
        rows.append(cached[path])
    rows.sort(key=lambda row: row[0].source_path)
    return tuple(row for row, _ in rows), "[" + ",".join(text for _, text in rows) + "]"


def called_files(
    *, function: Callable[..., object], allowed_roots: tuple[Path, ...], memo: IdentityPass
) -> set[Path]:
    """The first-party files holding `function` and everything it calls, transitively."""

    reached: set[Path] = set()
    visited: set[tuple[str, str]] = set()
    pending: list[object] = [function]
    while pending:
        obj: object = pending.pop()
        source_path: Path | None = memo.source_path(obj)
        if source_path is None:
            continue
        key: tuple[str, str] = (str(memo.resolved(source_path)), object_qualname(obj))
        if key in visited:
            continue
        visited.add(key)
        if is_first_party_source(source_path=source_path, allowed_roots=allowed_roots, memo=memo):
            reached.add(memo.resolved(source_path))
        pending.extend(called_targets(obj=obj, allowed_roots=allowed_roots, memo=memo))
    return reached


def called_targets(
    *, obj: object, allowed_roots: tuple[Path, ...], memo: IdentityPass
) -> list[object]:
    """The first-party objects `obj`'s source calls by name."""

    unwrapped: object = inspect.unwrap(cast(Any, obj))
    globals_map: Mapping[str, object] | None = getattr(
        class_anchor(unwrapped) or unwrapped, "__globals__", None
    )
    if globals_map is None:
        module: ModuleType | None = memo.module(obj)
        if module is None:
            return []
        globals_map = vars(module)
    targets: list[object] = []
    for ref in memo.references(obj):
        target: object | None = resolve_reference(ref=ref, globals_map=globals_map)
        if target is None or target is obj:
            continue
        target_path: Path | None = memo.source_path(target)
        if target_path is not None and is_first_party_source(
            source_path=target_path, allowed_roots=allowed_roots, memo=memo
        ):
            targets.append(target)
    return targets


def imported_closure(
    *, files: set[Path], allowed_roots: tuple[Path, ...], memo: IdentityPass
) -> set[Path]:
    """`files` and every first-party file their imports run, transitively."""

    search_roots: tuple[Path, ...] = tuple(
        dict.fromkeys(memo.resolved(Path(entry or ".")) for entry in (allowed_roots[0], *sys.path))
    )
    reached: set[Path] = set(files)
    pending: list[Path] = sorted(files)
    edges: dict[Path, tuple[Path, ...]] = memo.first_party_imports[allowed_roots]
    while pending:
        path: Path = pending.pop()
        if path not in edges:
            edges[path] = tuple(
                memo.resolved(imported)
                for imported in memo.imported_files(path=path, search_roots=search_roots)
                if is_first_party_source(source_path=imported, allowed_roots=allowed_roots, memo=memo)
            )
        for resolved in edges[path]:
            if resolved not in reached:
                reached.add(resolved)
                pending.append(resolved)
    return reached


def resolve_reference(*, ref: tuple[str, ...], globals_map: Mapping[str, object]) -> object | None:
    """The object a dotted call reference names, or None; a property or lazy `__getattr__` that raises reaches nothing."""

    if not ref:
        return None
    current: object | None = globals_map.get(ref[0])
    if current is None:
        return None
    attr: str
    for attr in ref[1:]:
        try:
            current = getattr(current, attr, None)
        except Exception:
            return None
        if current is None:
            return None
    return current


def is_first_party_source(
    *, source_path: Path, allowed_roots: tuple[Path, ...], memo: IdentityPass
) -> bool:
    """Whether the file is below an allowed root and outside virtualenv-like folders below it, not above it."""

    resolved: Path = memo.resolved(source_path)
    parts: tuple[str, ...] = memo.parts(resolved)
    root: Path
    for root in allowed_roots:
        if is_relative_to(path=resolved, root=root, memo=memo):
            below: tuple[str, ...] = parts[len(memo.parts(memo.resolved(root))) :]
            if not any(part in IGNORED_PATH_PARTS for part in below):
                return True
    return False


def object_qualname(obj: object) -> str:
    if inspect.ismodule(obj):
        return MODULE_QUALNAME
    return str(getattr(obj, "__qualname__", getattr(obj, "__name__", type(obj).__name__)))


def display_path(*, source_path: Path | None, roots: tuple[Path, ...], memo: IdentityPass) -> str:
    if source_path is None:
        return ""
    resolved: Path = memo.resolved(source_path)
    root: Path
    for root in sorted(
        (memo.resolved(path) for path in roots),
        key=lambda item: len(item.parts),
        reverse=True,
    ):
        if is_relative_to(path=resolved, root=root, memo=memo):
            return "/".join(resolved.parts[len(root.parts) :]) or "."
    return resolved.as_posix()


def is_relative_to(*, path: Path, root: Path, memo: IdentityPass) -> bool:
    """`path.is_relative_to(root.resolve())`, comparing each path's parts computed once per pass."""

    root_parts: tuple[str, ...] = memo.parts(memo.resolved(root))
    return memo.parts(path)[: len(root_parts)] == root_parts


def stable_json(value: object) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), default=repr)
