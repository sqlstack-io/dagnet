"""Exercise real DuckDB work across the execution deadline boundary."""

import subprocess
import sys
import time

import duckdb
import pytest

from dagnet.provider.classes.session import ProviderSession
from dagnet.runtime.execution_limits.exceptions import ExecutionDurationLimitError
from dagnet.runtime.execution_limits.main.execution_deadline_scope import execution_deadline_scope
from dagnet.runtime.execution_limits.main.tracked_statement_connection import (
    tracked_statement_connection,
)
from tests.e2e.src.dagnet.engine._test_types import MessageCase, TimeoutCase
from tests.e2e.src.dagnet.engine.helpers import GraphHost, Orders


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


@pytest.mark.parametrize(
    "test_case",
    [MessageCase("worker connection", "C414")],
    ids=lambda case: case.description,
)
@pytest.mark.timeout(15)
def test_given_a_slow_asset_when_the_graph_expires_then_its_reader_stays_blocked(
    test_case: MessageCase,
) -> None:
    orders: Orders = Orders()
    interrupted: list[str] = []
    with duckdb.connect(config={"threads": 1}) as connection:

        def slow_sales() -> int:
            with tracked_statement_connection(adapter=DuckConnection(), connection=connection):
                try:
                    connection.execute("select sum(sin(i)) from range(10000000000) t(i)")
                except duckdb.InterruptException:
                    interrupted.append("sales")
                    raise
            return 12

        with (
            pytest.raises(ExecutionDurationLimitError) as failure,
            ProviderSession({"orders": orders}) as session,
            execution_deadline_scope(
                max_duration_seconds=1, max_duration="1s", target_name="orders", remediation=None
            ),
        ):
            host: GraphHost = GraphHost(session, sales=slow_sales)
            host.engine.run_concurrent()
        assert failure.value.code == test_case.expected_message
        assert interrupted == ["sales"]
        assert "report" not in orders.events
        assert orders.events[-1] == "close"
        assert host.engine.slots.qsize() == 2
        assert connection.execute("select 42").fetchone() == (42,)


@pytest.mark.parametrize(
    "test_case",
    [TimeoutCase("one worker", 1, "C414"), TimeoutCase("two workers", 2, "C414")],
    ids=lambda case: case.description,
)
def test_given_a_stuck_python_worker_when_time_runs_out_then_the_graph_stops_waiting(
    test_case: TimeoutCase,
) -> None:
    started: float = time.monotonic()
    result: subprocess.CompletedProcess[str] = subprocess.run(
        [
            sys.executable,
            "-c",
            "from tests.e2e.src.dagnet.engine.helpers import stuck_build; "
            f"stuck_build({test_case.limit})",
        ],
        capture_output=True,
        text=True,
        timeout=15,
        check=False,
    )
    assert (result.returncode, result.stdout) == (1, ""), result.stderr
    assert test_case.expected_code in result.stderr
    assert "Stopped waiting for sales" in result.stderr
    assert 1 <= time.monotonic() - started < 10
