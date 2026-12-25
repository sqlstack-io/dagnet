"""Context names, dependency keys and identity settings for Python nodes."""

from __future__ import annotations

from contextvars import ContextVar
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from dagnet.python_nodes.classes.identity_pass import IdentityPass

CONTEXT_PARAMETER_NAMES: frozenset[str] = frozenset({"ctx", "context", "_ctx", "hook_context"})
ITEM_DEPENDENCY_KIND: str = "item"

#: Folders whose Python files are never a node's own code.
IGNORED_PATH_PARTS: frozenset[str] = frozenset(
    {".venv", "venv", "env", ".tox", ".nox", "site-packages", "dist-packages", "__pycache__"}
)
#: Where a project keeps its node modules, under its root.
PYTHON_NODE_ROOT: str = "python/nodes"
MODULE_DEPENDENCY_KIND: str = "module"
MODULE_QUALNAME: str = "<module>"
#: The identity pass whose source facts the identities built now share.
ACTIVE_IDENTITY_PASS: ContextVar[IdentityPass | None] = ContextVar("python_identity_pass", default=None)
