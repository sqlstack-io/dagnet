"""Signal process termination and cancel active work."""

from dagnet.runtime.execution_limits._helpers.cancel_active import (
    cancel_running_statements as cancel_running_statements,
)
from dagnet.runtime.execution_limits._helpers.running import termination


def request_termination() -> None:
    """Stop active work and reject new statements during process shutdown."""
    termination.set()
    cancel_running_statements()
