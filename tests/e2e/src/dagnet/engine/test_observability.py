"""A failed subscriber cannot replace a graph failure or silence the next subscriber."""

import pytest

from dagnet.provider.classes.session import ProviderSession
from dagnet.runtime.observability.classes.event_dispatcher import EventDispatcher
from dagnet.runtime.observability.classes.run_lifecycle import RunLifecycle
from dagnet.runtime.observability.main.dispatcher_scope import dispatcher_scope
from dagnet.runtime.observability.main.invocation_scope import invocation_scope
from dagnet.runtime.observability.main.run_scope import run_scope
from dagnet.runtime.observability.models import DispatchFailure, LifecycleEvent
from tests.e2e.src.dagnet.engine._test_types import RunCase
from tests.e2e.src.dagnet.engine.helpers import GraphHost, Orders


@pytest.mark.parametrize(
    "test_case",
    [RunCase("subscriber fails", ("run_started", "run_failed"))],
    ids=lambda case: case.description,
)
def test_given_a_broken_sink_when_a_node_fails_then_the_other_sink_gets_one_terminal(
    test_case: RunCase,
) -> None:
    health: list[DispatchFailure] = []
    events: list[LifecycleEvent] = []
    dispatcher: EventDispatcher = EventDispatcher(health_callback=health.append)

    def unavailable(event: LifecycleEvent) -> None:
        raise OSError("private sink detail")

    def reject() -> int:
        raise ValueError("private order detail")

    dispatcher.subscribe_lifecycle(subscriber=unavailable, accepts_opaque=False)
    dispatcher.subscribe_lifecycle(subscriber=events.append, accepts_opaque=False)
    with (
        pytest.raises(RuntimeError, match="private order detail"),
        invocation_scope("orders"),
        run_scope("daily"),
        dispatcher_scope(dispatcher),
        ProviderSession({"orders": Orders()}) as session,
        RunLifecycle(run_kind="build", selected_count=3, configured_concurrency=2, worker_count=2),
    ):
        host: GraphHost = GraphHost(session, sales=reject)
        host.engine.run_concurrent()
    assert tuple(event.event_type for event in events) == test_case.expected_keys
    assert all(event.invocation_id == "orders" and event.run_id == "daily" for event in events)
    assert events[-1].payload["error_type"] == "RuntimeError"
    assert "private order detail" not in repr(events)
    assert [item.error_type for item in health] == ["OSError", "OSError"]
    assert "private sink detail" not in repr(events)
    assert all(item.message == "private sink detail" for item in health)
