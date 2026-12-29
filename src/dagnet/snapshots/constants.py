"""Snapshot names and paths owned by the runtime."""

from dagnet.snapshots.models import ProjectLayout

DEFAULT: str = "default"
ROLES: str = "roles"
GIT_ADDED: str = "A"
GIT_DELETED: str = "D"
LAYOUT: ProjectLayout = ProjectLayout("dagnet_project.toml", "dagnet_local.toml")
EXCLUDED: frozenset[str] = frozenset(
    {
        LAYOUT.local,
        ".git",
        ".dagnet",
        ".venv",
        "__pycache__",
        ".env",
        "worker.toml",
        "server.toml",
    }
)
