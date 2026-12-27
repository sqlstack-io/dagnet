"""Results a check can report."""

from dagnet.engine.classes.base_python_node_context import BasePythonNodeContext
from dagnet.engine.classes.check_results import CheckResults
from dagnet.engine.models import PythonCheckResult


class CheckContext(BasePythonNodeContext, CheckResults[PythonCheckResult]):
    """Runtime context passed to a DagNet check function."""

    _result_type: type[PythonCheckResult] = PythonCheckResult
