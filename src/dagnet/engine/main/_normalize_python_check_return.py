"""Normalize a check return value."""

from dagnet.artifacts.exceptions import ArtifactError
from dagnet.engine.models import PythonCheckResult
from dagnet.python_nodes.types import PythonCheckSeverity


def normalize_python_check_return(
    *,
    returned: object,
    default_severity: PythonCheckSeverity,
) -> PythonCheckResult:
    """Normalize a raw Python check return value into a check result."""

    if isinstance(returned, PythonCheckResult):
        return returned
    if isinstance(returned, bool):
        return PythonCheckResult(
            passed=returned,
            severity=default_severity,
        )
    raise ArtifactError("Python checks must return PythonCheckResult, True, or False")
