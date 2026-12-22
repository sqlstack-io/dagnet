"""Runtime provider entrypoints for other Dagnet domains."""

from __future__ import annotations

from collections.abc import Callable

from dagnet.provider._helpers.injection import call_with_provider_injection
from dagnet.provider.classes.container import ProviderContainer
from dagnet.provider.classes.session import ProviderSession


def invoke_with_providers(
    *,
    function: Callable[..., object],
    context: object,
    providers: ProviderContainer | None = None,
    supplied_kwargs: dict[str, object] | None = None,
    host_name: str = "DagNet",
) -> object:
    """Call a Python node function with optional provider injection."""

    return call_with_provider_injection(
        function=function,
        context=context,
        providers=providers,
        supplied_kwargs=supplied_kwargs,
        host_name=host_name,
    )


def _empty_provider_container() -> ProviderContainer:
    """Return an empty provider container for contexts without runtime providers."""

    return ProviderSession({}).providers
