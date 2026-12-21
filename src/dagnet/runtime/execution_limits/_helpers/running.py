"""What a termination cancels process-wide: connections running a statement, and Python steps."""

from threading import Event

from dagnet.runtime.execution_limits.classes.active_connections import ActiveConnections
from dagnet.runtime.execution_limits.classes.step_cancellations import StepCancellations

running_statements: ActiveConnections = ActiveConnections()
running_steps: StepCancellations = StepCancellations()
termination = Event()


class CommandTerminated(KeyboardInterrupt):
    """The host requested process termination."""
