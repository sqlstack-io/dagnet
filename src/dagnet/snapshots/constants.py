"""Snapshot names and paths owned by the runtime."""

DEFAULT: str = "default"
REQUIRED: tuple[str, ...] = ("dagnet.toml", "project.py", "pyproject.toml", "uv.lock")
EXCLUDED: frozenset[str] = frozenset(
    {".git", ".dagnet", ".venv", "__pycache__", ".env", "worker.toml", "server.toml"}
)
