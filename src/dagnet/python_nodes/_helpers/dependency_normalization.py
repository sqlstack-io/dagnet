"""Dependency declaration normalization for Python-node decorators."""

from collections.abc import Callable

from dagnet.python_nodes.models import NodeSetRef, ResourceRef


def normalize_python_node_dependencies(
    value: Callable[..., object]
    | ResourceRef
    | NodeSetRef
    | tuple[Callable[..., object] | ResourceRef | NodeSetRef, ...]
    | list[Callable[..., object] | ResourceRef | NodeSetRef],
) -> tuple[Callable[..., object] | ResourceRef | NodeSetRef, ...]:
    if callable(value) or isinstance(value, (ResourceRef, NodeSetRef)):
        return (value,)
    return tuple(value)
