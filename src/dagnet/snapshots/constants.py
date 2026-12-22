"""Snapshot names and paths owned by the runtime."""

DEFAULT: str = "default"
ROLES: str = "roles"
PROJECT: str = "dagnet_project.toml"
LOCAL: str = "dagnet_local.toml"
REQUIRED: tuple[str, ...] = (PROJECT, "pyproject.toml", "uv.lock")
EXCLUDED: frozenset[str] = frozenset(
    {
        LOCAL,
        ".git",
        ".dagnet",
        ".venv",
        "__pycache__",
        ".env",
        "worker.toml",
        "server.toml",
    }
)
