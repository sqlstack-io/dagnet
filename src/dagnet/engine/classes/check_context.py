"""Results a check can report."""

from dagnet.engine.classes.base_python_node_context import BasePythonNodeContext
from dagnet.engine.models import PythonCheckResult
from dagnet.python_nodes.types import PythonCheckSeverity


class CheckContext(BasePythonNodeContext):
    """Runtime context passed to a DagNet check function."""

    def pass_(
        self,
        *,
        message: str | None = None,
        metadata: dict[str, object] | None = None,
    ) -> PythonCheckResult:
        """Return a passing check result."""

        return PythonCheckResult(
            passed=True,
            message=message,
            metadata={} if metadata is None else metadata,
        )

    def fail(
        self,
        *,
        message: str,
        metadata: dict[str, object] | None = None,
    ) -> PythonCheckResult:
        """Return a failing check result using the check's configured severity."""

        return PythonCheckResult(
            passed=False,
            message=message,
            metadata={} if metadata is None else metadata,
        )

    def warn(
        self,
        *,
        message: str,
        metadata: dict[str, object] | None = None,
    ) -> PythonCheckResult:
        """Return a warning check result regardless of decorator severity."""

        return PythonCheckResult(
            passed=False,
            message=message,
            metadata={} if metadata is None else metadata,
            severity=PythonCheckSeverity.WARN,
        )
