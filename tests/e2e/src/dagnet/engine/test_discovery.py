"""Pass a discovery snapshot to provider-backed Python nodes."""

import json

import pytest

from dagnet.provider.classes.session import ProviderSession
from dagnet.provider.main.runtime import invoke_with_providers
from dagnet.python_nodes.exceptions import PythonNodeDiscoveryError
from dagnet.python_nodes.main.discovered_result_json import discovered_result_json
from dagnet.python_nodes.models import Discovered, Item
from tests.e2e.src.dagnet.engine._test_types import MessageCase, RunCase
from tests.e2e.src.dagnet.engine.helpers import Orders, run_step


@pytest.mark.parametrize(
    "test_case",
    [RunCase("item dependencies", ("load:load", "fit:fit"))],
    ids=lambda case: case.description,
)
def test_given_a_discovered_set_when_invoked_then_each_item_gets_its_own_arguments(
    test_case: RunCase,
) -> None:
    items: Discovered = Discovered(
        (
            Item("load", args={"step": "load"}),
            Item("fit", depends_on=("load",), args={"step": "fit"}),
        )
    )
    orders: Orders = Orders()
    with ProviderSession({"orders": orders}) as session:
        snapshot: str = discovered_result_json(
            returned=items, functions=(run_step,), provider_names=frozenset(session.keys())
        )
        assert orders.events == []
        rows: list[dict] = json.loads(snapshot)["items"]
        assert rows[1]["depends_on"] == [{"item": "load"}]
        assert (
            tuple(
                invoke_with_providers(
                    function=run_step,
                    context=row["id"],
                    providers=session.providers,
                    supplied_kwargs=row["args"],
                )
                for row in rows
            )
            == test_case.expected_keys
        )
    assert orders.events == ["open", "load", "fit", "close"]


@pytest.mark.parametrize(
    "test_case",
    [MessageCase("missing argument", "item 'fit': args leave run_step's step unset")],
    ids=lambda case: case.description,
)
def test_given_an_invalid_item_when_discovering_then_it_fails_before_setup(
    test_case: MessageCase,
) -> None:
    orders: Orders = Orders()
    with (
        ProviderSession({"orders": orders}) as session,
        pytest.raises(PythonNodeDiscoveryError, match=test_case.expected_message),
    ):
        discovered_result_json(
            returned=Discovered((Item("fit"),)),
            functions=(run_step,),
            provider_names=frozenset(session.keys()),
        )
    assert orders.events == []
