"""Cancel every statement the process is running, as a termination request does."""

from __future__ import annotations

from collections.abc import Callable

from dagnet.runtime.execution_limits._helpers.cancellation import cancel_connection
from dagnet.runtime.execution_limits._helpers.running import (
    running_statements,
    running_steps,
    termination,
)


def cancel_running_statements(
    *, first_interrupt: bool = False, termination_requested: Callable[[], bool] = termination.is_set
) -> None:
    """Start step cancel callbacks, then cancel statements; a first interrupt spares its cleanup."""

    running_steps.cancel()
    if termination_requested():
        running_statements.terminate(cancel=cancel_connection)
        return
    _ = running_statements.cancel_running(
        cancel=lambda adapter, connection: cancel_connection(
            adapter=adapter, connection=connection
        ),
        spare_interrupt_cleanup=first_interrupt,
    )
