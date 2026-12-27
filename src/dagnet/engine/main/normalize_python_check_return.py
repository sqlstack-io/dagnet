"""Normalize a check return value."""

from dagnet.engine.types import CheckResult
from dagnet.python_nodes.types import PythonCheckSeverity


def normalize_python_check_return[ResultT: CheckResult](
    *,
    returned: object,
    result_type: type[ResultT],
    error: type[Exception],
    default_severity: PythonCheckSeverity,
) -> ResultT:
    """Normalize a raw Python check return value into a check result."""

    if isinstance(returned, result_type):
        return returned
    if isinstance(returned, bool):
        return result_type(
            passed=returned,
            severity=default_severity,
        )
    raise error("Python checks must return PythonCheckResult, True, or False")
