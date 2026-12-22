"""Invocation identity scope entrypoint."""

from collections.abc import Iterator
from contextlib import contextmanager

from dagnet.runtime.observability._helpers.identity import invocation_scope as _invocation_scope
from dagnet.runtime.observability.models import ExecutionIdentity


@contextmanager
def invocation_scope(
    invocation_id: str | None = None, *, producer: tuple[str, str] | None = None
) -> Iterator[ExecutionIdentity]:
    """Install an invocation identity and its host's optional product name and version."""

    with _invocation_scope(invocation_id=invocation_id, producer=producer) as identity:
        yield identity
