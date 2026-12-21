from __future__ import annotations

import asyncio

import pytest

from dagnet.runtime.observability.classes.event_dispatcher import EventDispatcher
from dagnet.runtime.observability.classes.statement_lifecycle import StatementLifecycle
from dagnet.runtime.observability.main.dispatcher_scope import dispatcher_scope
from dagnet.runtime.observability.main.invocation_scope import invocation_scope
from dagnet.runtime.observability.models import LifecycleEvent
from tests.unit.src.dagnet.runtime.observability._test_types import (
    ErrorCodePrivacyCase,
    HandledFailureCase,
    StatementKindPrivacyCase,
    StatementLifecycleCase,
)
from tests.unit.src.dagnet.runtime.observability.helpers import (
    run_copied_context_thread_statement,
    run_delayed_task_lifecycles,
    run_overlapping_task_lifecycles,
    statement_event_types_by_id,
)


class _CodedError(RuntimeError):
    def __init__(self, *, attribute_name: str, code: object) -> None:
        super().__init__("driver failure")
        setattr(self, attribute_name, code)


class _SecretCode:
    def __str__(self) -> str:
        return "secret-object-code"


@pytest.mark.parametrize(
    "test_case",
    [
        StatementLifecycleCase(
            description="delayed inherited child context becomes an independent owner",
            sql="SELECT parent",
            parameters=(),
            expected_event_types=(
                "statement_started",
                "statement_completed",
                "statement_started",
                "statement_submitted",
                "statement_completed",
            ),
            expected_batch_size=0,
        )
    ],
    ids=lambda case: case.description,
)
def test_given_delayed_child_task_when_parent_exits_then_child_owns_distinct_lifecycle(
    test_case: StatementLifecycleCase,
) -> None:
    events: list[LifecycleEvent] = []
    dispatcher: EventDispatcher = EventDispatcher()
    dispatcher.subscribe_lifecycle(subscriber=events.append, accepts_opaque=False)
    asyncio.run(run_delayed_task_lifecycles(dispatcher=dispatcher, sql=test_case.sql))

    assert tuple(event.event_type for event in events) == test_case.expected_event_types
    assert len({event.statement_id for event in events}) == 2
    assert events[2].payload.get("query_id") is None
    assert events[3].payload["query_id"] == "query-child"
    assert events[4].payload["query_id"] == "query-child"


@pytest.mark.parametrize(
    "test_case",
    [
        StatementLifecycleCase(
            description="overlapping inherited child contexts own independent lifecycle facts",
            sql="SELECT parent",
            parameters=(),
            expected_event_types=(
                "statement_started",
                "statement_submitted",
                "statement_completed",
            ),
            expected_batch_size=0,
        )
    ],
    ids=lambda case: case.description,
)
def test_given_overlapping_child_tasks_when_parent_is_active_then_each_has_one_lifecycle(
    test_case: StatementLifecycleCase,
) -> None:
    events: list[LifecycleEvent] = []
    dispatcher: EventDispatcher = EventDispatcher()
    dispatcher.subscribe_lifecycle(subscriber=events.append, accepts_opaque=False)

    asyncio.run(run_overlapping_task_lifecycles(dispatcher=dispatcher, sql=test_case.sql))

    grouped: dict[str | None, tuple[str, ...]] = statement_event_types_by_id(events)
    assert len(grouped) == 3
    assert tuple(grouped.values()).count(test_case.expected_event_types) == 2
    assert tuple(grouped.values()).count(("statement_started", "statement_completed")) == 1
    assert sum(event.event_type == "statement_started" for event in events) == 3
    assert (
        sum(event.event_type in {"statement_completed", "statement_failed"} for event in events)
        == 3
    )
    assert {event.payload.get("query_id") for event in events} == {None, "query-a", "query-b"}


@pytest.mark.parametrize(
    "test_case",
    [
        StatementLifecycleCase(
            description="copied context in another thread owns an independent lifecycle",
            sql="SELECT parent",
            parameters=(),
            expected_event_types=(
                "statement_started",
                "statement_started",
                "statement_submitted",
                "statement_completed",
                "statement_completed",
            ),
            expected_batch_size=0,
        )
    ],
    ids=lambda case: case.description,
)
def test_given_copied_context_in_thread_when_parent_is_active_then_ids_remain_independent(
    test_case: StatementLifecycleCase,
) -> None:
    events: list[LifecycleEvent] = []
    dispatcher: EventDispatcher = EventDispatcher()
    dispatcher.subscribe_lifecycle(subscriber=events.append, accepts_opaque=False)

    with (
        invocation_scope("inv-thread-context"),
        dispatcher_scope(dispatcher),
        StatementLifecycle(adapter="thread", sql=test_case.sql, intent="execute"),
    ):
        run_copied_context_thread_statement()

    assert tuple(event.event_type for event in events) == test_case.expected_event_types
    assert len({event.statement_id for event in events}) == 2
    assert events[2].payload["query_id"] == "query-thread"
    assert events[3].payload["query_id"] == "query-thread"


@pytest.mark.parametrize(
    "test_case",
    [
        StatementKindPrivacyCase(
            description="keyword followed by private block comment",
            sql="SELECT/* private-block-comment */ 1",
            expected_statement_kind="SELECT",
            private_fragments=("private-block-comment",),
        ),
        StatementKindPrivacyCase(
            description="private leading line comment",
            sql="-- private-line-comment\nSELECT 1",
            expected_statement_kind="UNKNOWN",
            private_fragments=("private-line-comment",),
        ),
        StatementKindPrivacyCase(
            description="non-keyword-leading private text",
            sql="123 private-non-keyword",
            expected_statement_kind="UNKNOWN",
            private_fragments=("private-non-keyword",),
        ),
        StatementKindPrivacyCase(
            description="empty SQL text",
            sql="",
            expected_statement_kind="UNKNOWN",
            private_fragments=(),
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_sql_text_when_publishing_statement_then_kind_is_safe_and_private_text_is_absent(
    test_case: StatementKindPrivacyCase,
) -> None:
    events: list[LifecycleEvent] = []
    dispatcher: EventDispatcher = EventDispatcher()
    dispatcher.subscribe_lifecycle(subscriber=events.append, accepts_opaque=False)

    with (
        invocation_scope("inv-kind-privacy"),
        dispatcher_scope(dispatcher),
        StatementLifecycle(adapter="duckdb", sql=test_case.sql, intent="execute"),
    ):
        pass

    assert events[0].payload["statement_kind"] == test_case.expected_statement_kind
    encoded_events: str = repr(events)
    assert all(fragment not in encoded_events for fragment in test_case.private_fragments)


@pytest.mark.parametrize(
    "test_case",
    [
        ErrorCodePrivacyCase(
            description="safe SQLSTATE code",
            attribute_name="sqlstate",
            code="23505",
            expected_error_code="23505",
            private_fragments=(),
        ),
        ErrorCodePrivacyCase(
            description="safe numeric errno",
            attribute_name="errno",
            code=1045,
            expected_error_code="1045",
            private_fragments=(),
        ),
        ErrorCodePrivacyCase(
            description="unsafe secret-bearing code",
            attribute_name="code",
            code="secret customer password",
            expected_error_code=None,
            private_fragments=("secret customer password",),
        ),
        ErrorCodePrivacyCase(
            description="unsafe object code",
            attribute_name="code",
            code=_SecretCode(),
            expected_error_code=None,
            private_fragments=("secret-object-code",),
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_driver_error_code_when_failing_statement_then_only_safe_identifier_is_published(
    test_case: ErrorCodePrivacyCase,
) -> None:
    events: list[LifecycleEvent] = []
    dispatcher: EventDispatcher = EventDispatcher()
    dispatcher.subscribe_lifecycle(subscriber=events.append, accepts_opaque=False)
    error: _CodedError = _CodedError(attribute_name=test_case.attribute_name, code=test_case.code)

    with (
        invocation_scope("inv-code-privacy"),
        dispatcher_scope(dispatcher),
        StatementLifecycle(adapter="postgres", sql="SELECT 1", intent="execute") as lifecycle,
    ):
        lifecycle.failed(error=error)

    assert events[-1].payload.get("error_code") == test_case.expected_error_code
    encoded_events: str = repr(events)
    assert all(fragment not in encoded_events for fragment in test_case.private_fragments)


class _StatementTimeoutError(Exception):
    pass


@pytest.mark.parametrize(
    "test_case",
    [
        HandledFailureCase(
            description="a failure the caller recovers from is marked handled",
            error=_StatementTimeoutError("statement timed out"),
            expected_outcome="handled",
        ),
        HandledFailureCase(
            description="any other failure stays a failure",
            error=ValueError("division by zero"),
            expected_outcome=None,
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_a_handled_failure_scope_when_a_statement_fails_then_only_recovered_failures_are_handled(
    test_case: HandledFailureCase,
) -> None:
    events: list[LifecycleEvent] = []
    dispatcher: EventDispatcher = EventDispatcher()
    dispatcher.subscribe_lifecycle(subscriber=events.append, accepts_opaque=False)

    with (
        invocation_scope("inv-handled-failure"),
        dispatcher_scope(dispatcher),
        StatementLifecycle.handled_failure_scope(
            lambda error: isinstance(error, _StatementTimeoutError)
        ),
        StatementLifecycle(adapter="snowflake", sql="SELECT 1", intent="execute") as lifecycle,
    ):
        lifecycle.failed(error=test_case.error)

    assert events[-1].event_type == "statement_failed"
    assert events[-1].payload.get("outcome") == test_case.expected_outcome
