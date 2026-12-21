"""Exercise a real worker pool and provider injection across an unselected node."""

import pytest

from dagnet.engine.models import SchedulerState
from dagnet.provider.classes.session import ProviderSession
from tests.e2e.src.dagnet.engine._test_types import RunCase
from tests.e2e.src.dagnet.engine.helpers import GraphHost, Orders


@pytest.mark.parametrize(
    "test_case",
    [RunCase("two roots", ("refunds", "sales", "report"))],
    ids=lambda case: case.description,
)
def test_given_unselected_middle_when_running_then_both_parents_finish_before_reader(
    test_case: RunCase,
) -> None:
    orders: Orders = Orders()
    with ProviderSession({"orders": orders}) as session:
        host: GraphHost = GraphHost(session, sales=lambda: 12)
        assert orders.events == []
        host.engine.run_concurrent()
    assert sorted(orders.events[1:3]) + orders.events[3:-1] == list(test_case.expected_keys)
    assert host.results == {"sales": 12, "refunds": 3, "report": 9}
    assert (orders.events[0], orders.events[-1]) == ("open", "close")
    assert SchedulerState(running=2, ready=0, waiting=1, limit=2) in host.states
    assert host.states[-1] == SchedulerState(running=0, ready=0, waiting=0, limit=2)


@pytest.mark.parametrize(
    "test_case",
    [RunCase("one rejected parent", ("refunds", "sales"))],
    ids=lambda case: case.description,
)
def test_given_a_failing_parent_when_running_then_the_reader_never_starts(
    test_case: RunCase,
) -> None:
    def reject() -> int:
        raise ValueError("rejected sales")

    orders: Orders = Orders()
    with (
        pytest.raises(RuntimeError, match="running .*sales.*rejected sales") as error,
        ProviderSession({"orders": orders}) as session,
    ):
        host: GraphHost = GraphHost(session, sales=reject)
        host.engine.run_concurrent()
    assert isinstance(error.value.__cause__, ValueError)
    assert sorted(orders.events[1:-1]) == list(test_case.expected_keys)
    assert host.results == {"refunds": 3}
    assert host.engine.failure_stopped
    assert not host.engine.in_flight
    assert host.engine.slots.qsize() == 2
    assert (orders.events[0], orders.events[-1]) == ("open", "close")
