"""Results a check can report."""

from dagnet.engine.types import CheckResult
from dagnet.python_nodes.types import PythonCheckSeverity


class CheckResults[ResultT: CheckResult]:
    """Construct results with the host’s public result class."""

    _result_type: type[ResultT]

    def pass_(
        self,
        *,
        message: str | None = None,
        metadata: dict[str, object] | None = None,
    ) -> ResultT:
        """Return a passing check result."""

        return self._result_type(
            passed=True,
            message=message,
            metadata={} if metadata is None else metadata,
        )

    def fail(
        self,
        *,
        message: str,
        metadata: dict[str, object] | None = None,
    ) -> ResultT:
        """Return a failing check result using the check's configured severity."""

        return self._result_type(
            passed=False,
            message=message,
            metadata={} if metadata is None else metadata,
        )

    def warn(
        self,
        *,
        message: str,
        metadata: dict[str, object] | None = None,
    ) -> ResultT:
        """Return a warning check result regardless of decorator severity."""

        return self._result_type(
            passed=False,
            message=message,
            metadata={} if metadata is None else metadata,
            severity=PythonCheckSeverity.WARN,
        )
