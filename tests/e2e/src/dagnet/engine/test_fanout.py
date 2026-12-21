"""Item work shares the worker budget with the rest of the graph."""

from threading import Barrier

import pytest

from dagnet.provider.classes.session import ProviderSession
from tests.e2e.src.dagnet.engine._test_types import Item, LimitCase, RunCase
from tests.e2e.src.dagnet.engine.helpers import GraphHost, Orders, Peak


@pytest.mark.parametrize(
    "test_case",
    [RunCase("more items than slots", ("sales", "refunds", "report"))],
    ids=lambda case: case.description,
)
def test_given_extra_items_when_fanning_out_then_slots_are_shared_and_returned(
    test_case: RunCase,
) -> None:
    peak: Peak = Peak(2)
    slots: list[int] = []
    items: tuple[Item, ...] = tuple(Item(i) for i in range(12))
    observed: list[Item] = []

    def dispatch(item: Item, slot: int) -> Item:
        slots.append(slot)
        peak.work()
        return item

    def fan_out(*, key: str, slot: int) -> int:
        observed.extend(
            host.engine.run_subwork(
                key=key, slot=slot, items=items, concurrency=8, execute=dispatch
            )
        )
        return len(observed)

    with ProviderSession({"orders": Orders()}) as session:
        host: GraphHost = GraphHost(session, sales=lambda: 12)
        host.engine.coordinate(coordinating=lambda key: key == "report", runner=fan_out)
        host.engine.run_concurrent()
    assert set(host.results) == set(test_case.expected_keys)
    assert tuple(observed) == items
    assert len(slots) == len(items)
    assert set(slots[:2]) == {1, 2}
    assert (peak.calls, peak.maximum, peak.active) == (12, 2, 0)
    assert host.engine.subworkers == 0
    assert host.engine.slots.qsize() == 2


@pytest.mark.parametrize(
    "test_case",
    [RunCase("one rejected batch", ("sales", "refunds"))],
    ids=lambda case: case.description,
)
def test_given_a_failed_item_when_siblings_are_running_then_both_successes_survive(
    test_case: RunCase,
) -> None:
    first_wave: Barrier = Barrier(3, timeout=5)
    rejected: ValueError = ValueError("invalid order quantity")
    observed: list[Item] = []

    def dispatch(item: Item, slot: int) -> Item:
        first_wave.wait()
        return Item(item.index, {2: rejected}.get(item.index))

    def batches(*, key: str, slot: int) -> int:
        observed.extend(
            host.engine.run_subwork(
                key=key,
                slot=slot,
                items=(Item(2), Item(3), Item(4)),
                concurrency=3,
                execute=dispatch,
            )
        )
        assert observed[0].failure is not None
        raise observed[0].failure

    with ProviderSession({"orders": Orders()}) as session:
        host: GraphHost = GraphHost(session, sales=lambda: 12, limit=3)
        host.engine.coordinate(coordinating=lambda key: key == "report", runner=batches)
        with pytest.raises(RuntimeError, match="invalid order quantity") as failure:
            host.engine.run_concurrent()
    assert failure.value.__cause__ is rejected
    assert observed == [Item(2, rejected), Item(3), Item(4)]
    assert host.engine.completed == set(test_case.expected_keys)
    assert host.engine.subworkers == 0
    assert host.engine.slots.qsize() == 3


@pytest.mark.parametrize(
    "test_case",
    [LimitCase("two slots", 2), LimitCase("three slots", 3)],
    ids=lambda case: case.description,
)
def test_given_more_ready_roots_than_slots_when_running_then_the_peak_is_bounded(
    test_case: LimitCase,
) -> None:
    roots: tuple[str, ...] = tuple(f"orders_{i}" for i in range(12))
    peak: Peak = Peak(test_case.expected_peak)

    class Exports(GraphHost):
        def asset(self, ctx: str, orders: Orders) -> int:
            peak.work()
            return 1

        def report(self, ctx: str, orders: Orders) -> int:
            return sum(self.results.values())

    with ProviderSession({"orders": Orders()}) as session:
        host: Exports = Exports(
            session, sales=lambda: 12, limit=test_case.expected_peak, roots=roots
        )
        host.engine.run_concurrent()
    assert host.results == {**dict.fromkeys(roots, 1), "report": 12}
    assert (peak.calls, peak.maximum, peak.active) == (12, test_case.expected_peak, 0)
    assert host.engine.slots.qsize() == test_case.expected_peak
