"""Exercise real DuckDB work across the execution deadline boundary."""

import time

import duckdb
import pytest

from dagnet.runtime.execution_limits.exceptions import ExecutionDurationLimitError
from dagnet.runtime.execution_limits.main.execution_deadline_scope import execution_deadline_scope
from dagnet.runtime.execution_limits.main.tracked_statement_connection import (
    tracked_statement_connection,
)
from tests.e2e.src.dagnet.engine._test_types import MessageCase


class DuckConnection:
    def interrupt_connection(self, connection: duckdb.DuckDBPyConnection) -> bool:
        connection.interrupt()
        return True


@pytest.mark.parametrize(
    "test_case",
    [MessageCase("running query", "Maximum duration:  1s")],
    ids=lambda case: case.description,
)
@pytest.mark.timeout(15)
def test_given_a_busy_connection_when_the_build_expires_then_it_is_interrupted_and_reusable(
    test_case: MessageCase,
) -> None:
    with duckdb.connect(config={"threads": 1}) as connection:
        started: float = time.monotonic()
        with (
            pytest.raises(ExecutionDurationLimitError) as failure,
            execution_deadline_scope(
                max_duration_seconds=1, max_duration="1s", target_name="orders", remediation=None
            ),
            tracked_statement_connection(adapter=DuckConnection(), connection=connection),
        ):
            connection.execute("select sum(sin(i)) from range(10000000000) t(i)")
        assert 1 <= time.monotonic() - started < 10
        assert failure.value.code == "C414"
        assert test_case.expected_message in str(failure.value)
        assert "targets.orders.execution_limits.max_duration" in str(failure.value)
        assert isinstance(failure.value.__cause__, duckdb.InterruptException)
        assert connection.execute("select 42").fetchone() == (42,)
