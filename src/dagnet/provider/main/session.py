"""Provider session entrypoint for other Dagnet domains."""

from __future__ import annotations

from collections.abc import Callable

from dagnet.provider.models import DiscoveredProvider
from dagnet.provider._helpers.session import (
    build_provider_session as _build_provider_session,
)
from dagnet.provider._helpers.session import (
    provider_session_scope as provider_session_scope,
)
from dagnet.provider.classes.session import ProviderSession, shared_session


def build_provider_session(
    *,
    discovered_providers: tuple[DiscoveredProvider, ...],
    setup_context: object | None = None,
    allow_shared: bool = True,
    current_session: Callable[[], ProviderSession | None] = shared_session.get,
) -> ProviderSession:
    """Build a runtime provider session with fresh provider instances."""

    return _build_provider_session(
        discovered_providers=discovered_providers,
        setup_context=setup_context,
        allow_shared=allow_shared,
        current_session=current_session,
    )
