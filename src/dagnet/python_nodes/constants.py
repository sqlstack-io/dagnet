"""Context names, dependency keys and identity settings for Python nodes."""

CONTEXT_PARAMETER_NAMES: frozenset[str] = frozenset({"ctx", "context", "_ctx", "hook_context"})
ITEM_DEPENDENCY_KIND: str = "item"
GPU: str = "gpu"

IGNORED_PATH_PARTS: frozenset[str] = frozenset(
    {".venv", "venv", "env", ".tox", ".nox", "site-packages", "dist-packages", "__pycache__"}
)
PYTHON_NODE_ROOT: str = "python/nodes"
PYTHON_PROVIDER_ROOT: str = "python/providers"
MODULE_DEPENDENCY_KIND: str = "module"
MODULE_QUALNAME: str = "<module>"
