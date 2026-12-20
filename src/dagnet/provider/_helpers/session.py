"""Helpers for building runtime provider sessions."""

from __future__ import annotations

from collections.abc import Iterator
from contextlib import contextmanager
from dataclasses import dataclass

from dagnet.provider.classes.provider import Provider
from dagnet.provider.classes.session import ProviderSession, shared_session


@dataclass(frozen=True)
class DiscoveredProvider:
    name: str
    provider_class: type[Provider]


@contextmanager
def provider_session_scope(session: ProviderSession) -> Iterator[None]:
    """Share the caller-owned session with exporters for this invocation."""
    session.hold_open()
    token = shared_session.set(session)
    try:
        yield
    finally:
        shared_session.reset(token)
        session.release()


def build_provider_session(
    *,
    discovered_providers: tuple[DiscoveredProvider, ...],
    setup_context: object | None = None,
    allow_shared: bool = True,
) -> ProviderSession:
    """Build a runtime provider session that reads each provider's settings on first use."""

    shared = shared_session.get()
    if (
        allow_shared
        and shared is not None
        and set(shared.keys()) == {p.name for p in discovered_providers}
    ):
        return shared
    return ProviderSession(
        {},
        setup_context=setup_context,
        deferred={
            discovered_provider.name: discovered_provider.provider_class
            for discovered_provider in discovered_providers
        },
    )
