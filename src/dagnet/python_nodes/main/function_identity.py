"""One loaded node function's identity, found from its own file, as a build's result cache keys it."""

import inspect
from collections.abc import Callable
from pathlib import Path

from dagnet.python_nodes._helpers.identity_closure import node_project_dir
from dagnet.python_nodes.exceptions import PythonNodeDiscoveryError
from dagnet.python_nodes.main.python_identity import python_identity


def function_identity(function: Callable[..., object]) -> str:
    """`function`'s identity: its own file and every first-party module it reaches, as the compile hashes a node."""
    unwrapped: Callable[..., object] = inspect.unwrap(function)
    path: str | None = inspect.getsourcefile(unwrapped)
    try:
        inspect.getsource(unwrapped)
    except (OSError, TypeError):
        path = None
    if path is None:
        raise PythonNodeDiscoveryError(f"{function.__name__} has no readable source to identify its code by")
    return python_identity(
        node_type="asset",
        node_name=function.__name__,
        function=function,
        project_dir=node_project_dir(Path(path).resolve()),
        decorator_config={},
    ).version_hash
