"""Item work shares the worker budget with the rest of the graph."""

from threading import Barrier

import pytest

from dagnet.provider.classes.session import ProviderSession
from tests.e2e.src.dagnet.engine._test_types import Item, RunCase
from tests.e2e.src.dagnet.engine.helpers import GraphHost, Orders


@pytest.mark.parametrize(
    "test_case",
    [RunCase("more items than slots", ("sales", "refunds", "report"))],
    ids=lambda case: case.description,
)
def test_given_extra_items_when_fanning_out_then_slots_are_shared_and_returned(
    test_case: RunCase,
) -> None:
    first_pair: Barrier = Barrier(2, timeout=5)
    slots: list[int] = []
    items: tuple[Item, ...] = tuple(Item(i) for i in range(12))
    observed: list[Item] = []

    def execute(item: Item, slot: int) -> Item:
        slots.append(slot)
        return item

    def together(item: Item, slot: int) -> Item:
        first_pair.wait()
        return execute(item, slot)

    def dispatch(item: Item, slot: int) -> Item:
        return {0: together, 1: together}.get(item.index, execute)(item, slot)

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
    assert host.engine.subworkers == 0
    assert host.engine.slots.qsize() == 2
