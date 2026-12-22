"""Public decorator for DagNet checks."""

from dagnet.engine.classes.check_context import CheckContext
from dagnet.engine.models import PythonCheckResult
from dagnet.python_nodes.main.apply_check import apply_check as check
from dagnet.python_nodes.main.read_check_definition import (
    read_check_definition as get_check_definition,
)

__all__ = ("CheckContext", "PythonCheckResult", "check", "get_check_definition")
