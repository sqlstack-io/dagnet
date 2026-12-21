"""Apply Dagnet lifecycle-hook metadata to a Python function."""

from __future__ import annotations

from collections.abc import Callable
from typing import Any, cast

from dagnet.python_nodes._helpers.attachment import attach_definition
from dagnet.python_nodes._helpers.description_resolution import resolve_description
from dagnet.python_nodes.exceptions import PythonNodeDiscoveryError
from dagnet.python_nodes.models import HookDefinition, SqlResourceRef


def apply_hook(
    *,
    function: Callable[..., object] | None = None,
    name: str | None = None,
    description: str | None = None,
    reads: SqlResourceRef | tuple[SqlResourceRef, ...] | list[SqlResourceRef] = (),
) -> Callable[..., object] | Callable[[Callable[..., object]], Callable[..., object]]:
    """Apply Dagnet lifecycle-hook metadata to a Python function."""

    references: tuple[SqlResourceRef, ...] = (
        (reads,) if isinstance(reads, SqlResourceRef) else tuple(reads)
    )
    if any(not isinstance(item, SqlResourceRef) for item in references):
        raise PythonNodeDiscoveryError("hook reads must be resource references")
    normalized_reads: tuple[SqlResourceRef, ...] = tuple(dict.fromkeys(references))

    def decorate(inner: Callable[..., object]) -> Callable[..., object]:
        inner_function: Any = cast(Any, inner)
        definition: HookDefinition = HookDefinition(
            name=name or inner_function.__name__,
            description=resolve_description(function=inner, description=description),
            reads=normalized_reads,
        )
        return attach_definition(
            function=inner,
            attribute_name="__sqlbuild_hook__",
            definition=definition,
        )

    return decorate(function) if function is not None else decorate
