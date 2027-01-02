"""Apply Dagnet asset metadata to a Python function."""

from __future__ import annotations

from collections.abc import Callable, Mapping, Sequence
from typing import Any, cast

from dagnet.python_nodes._helpers.attachment import attach_definition
from dagnet.python_nodes._helpers.dependency_normalization import (
    normalize_python_node_dependencies,
)
from dagnet.python_nodes._helpers.description_resolution import resolve_description
from dagnet.python_nodes._helpers.lineage_normalization import normalize_column_lineage
from dagnet.python_nodes.exceptions import PythonNodeDiscoveryError
from dagnet.python_nodes.main.cancel_grace_seconds import cancel_grace_seconds
from dagnet.python_nodes.main.normalize_columns import normalize_columns
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.main.read_discover_definition import read_discover_definition
from dagnet.python_nodes.models import (
    AssetDefinition,
    ColumnLineageRef,
    DiscoverDefinition,
    NodeSetRef,
    ResourceRef,
    RetryPolicy,
    SourceColumnEntry,
)
from dagnet.python_nodes.types import ColumnLineageRefSpec, PythonNodeColumnSpec
from dagnet.resources.models import Resources


def apply_asset(  # noqa: PLR0913
    *,
    function: Callable[..., object] | None = None,
    name: str | None = None,
    depends_on: Callable[..., object]
    | ResourceRef
    | NodeSetRef
    | tuple[Callable[..., object] | ResourceRef | NodeSetRef, ...]
    | list[Callable[..., object] | ResourceRef | NodeSetRef] = (),
    tags: Sequence[str] = (),
    group: str | None = None,
    description: str | None = None,
    meta: dict[str, object] | None = None,
    columns: Sequence[PythonNodeColumnSpec | SourceColumnEntry] = (),
    column_lineage: Mapping[str, Sequence[ColumnLineageRefSpec | ColumnLineageRef]]
    | None = None,
    retry: RetryPolicy | None = None,
    for_each: Callable[..., object] | None = None,
    targets: Sequence[str] = (),
    cancel_grace: str | None = None,
    retention: str = "keep",
    cache: bool = False,
    resources: Resources | str | None = None,
    _column_class: type[SourceColumnEntry] = SourceColumnEntry,
) -> Callable[..., object] | Callable[[Callable[..., object]], Callable[..., object]]:
    """Apply Dagnet asset metadata to a Python function."""

    if not isinstance(cache, bool):
        raise PythonNodeDiscoveryError("cache must be a boolean")
    if resources is not None and not isinstance(resources, (Resources, str)):
        raise PythonNodeDiscoveryError(
            "resources must be a Resources request or profile name"
        )
    grace_seconds: int | None = cancel_grace_seconds(cancel_grace=cancel_grace)
    producer: AssetDefinition | None = read_asset_definition(for_each) if for_each is not None else None
    discovered_by: str | None = None if producer else _discover_name(for_each)
    declared: tuple[str, ...] = _declared_targets(
        for_each=for_each, targets=tuple(targets)
    )
    normalized_deps: tuple[Callable[..., object] | ResourceRef | NodeSetRef, ...] = (
        normalize_python_node_dependencies(depends_on)
    )
    if producer is not None and for_each is not None and for_each not in normalized_deps:
        normalized_deps = (for_each, *normalized_deps)

    def decorate(inner: Callable[..., object]) -> Callable[..., object]:
        inner_function: Any = cast(Any, inner)
        if producer is not None:
            inner_function.__dagnet_runtime_producer__ = producer.name
        definition: AssetDefinition = AssetDefinition(
            name=name or inner_function.__name__,
            depends_on=normalized_deps,
            tags=tuple(tags),
            group=group,
            description=resolve_description(function=inner, description=description),
            meta=meta,
            columns=normalize_columns(columns=columns, column_class=_column_class),
            column_lineage=normalize_column_lineage(column_lineage),
            retry=retry,
            for_each=discovered_by,
            targets=declared,
            cancel_grace=cancel_grace,
            cancel_grace_seconds=grace_seconds,
            retention=retention,
            cache=cache,
            resources=resources,
        )
        return attach_definition(
            function=inner,
            attribute_name="__sqlbuild_asset__",
            definition=definition,
        )

    return decorate(function) if function is not None else decorate


def _discover_name(for_each: Callable[..., object] | None) -> str | None:
    """The name of the discover function `for_each` names; anything else is refused."""

    if for_each is None:
        return None
    definition: DiscoverDefinition | None = read_discover_definition(for_each)
    if definition is None:
        raise PythonNodeDiscoveryError(
            "for_each takes a function decorated with @discover or @asset"
        )
    return definition.name


def _declared_targets(
    *, for_each: Callable[..., object] | None, targets: tuple[str, ...]
) -> tuple[str, ...]:
    """The asset's targets: a `for_each` asset that names none exists only where its set does."""

    if for_each is None:
        return targets
    definition: AssetDefinition | DiscoverDefinition | None = read_asset_definition(for_each) or read_discover_definition(for_each)
    if definition is None or not definition.targets:
        return targets
    outside: list[str] = [name for name in targets if name not in definition.targets]
    if outside:
        raise PythonNodeDiscoveryError(
            f"for_each set {definition.name} exists only on {', '.join(definition.targets)}, "
            f"not on {', '.join(outside)}"
        )
    return targets or definition.targets
