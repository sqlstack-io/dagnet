"""Provider configuration is resolved at first use, not while planning."""

import pytest

from dagnet.provider.classes.provider import Provider
from dagnet.provider.classes.session import ProviderSession
from dagnet.provider.exceptions import ProviderSetupError
from dagnet.provider.main.runtime import invoke_with_providers
from tests.e2e.src.dagnet.provider._test_types import InjectionCase


class Region(Provider):
    dagnet_orders_region: str


@pytest.mark.parametrize(
    "test_case",
    [InjectionCase("missing setting", "region", "dagnet_orders_region: Field required")],
    ids=lambda case: case.description,
)
def test_given_missing_settings_when_running_then_only_nodes_using_the_provider_fail(
    test_case: InjectionCase, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("DAGNET_ORDERS_REGION", raising=False)
    with ProviderSession({}, deferred={test_case.parameter: Region}) as session:
        assert (
            invoke_with_providers(
                function=lambda ctx: ctx, context="orders", providers=session.providers
            )
            == "orders"
        )
        with pytest.raises(ProviderSetupError, match=test_case.expected_value):
            invoke_with_providers(
                function=lambda ctx, region: region, context="orders", providers=session.providers
            )
        assert (
            invoke_with_providers(
                function=lambda ctx: ctx, context="returns", providers=session.providers
            )
            == "returns"
        )


@pytest.mark.parametrize(
    "test_case",
    [InjectionCase("explicit override", "region", "west")],
    ids=lambda case: case.description,
)
def test_given_an_environment_default_when_configuring_a_provider_then_explicit_input_wins(
    test_case: InjectionCase, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("DAGNET_ORDERS_REGION", "east")
    assert Region().dagnet_orders_region == "east"
    with ProviderSession({test_case.parameter: Region(dagnet_orders_region="west")}) as session:
        assert (
            invoke_with_providers(
                function=lambda ctx, region: region.dagnet_orders_region,
                context="orders",
                providers=session.providers,
            )
            == test_case.expected_value
        )
