"""An immutable code identity and its checkout provenance."""

from dataclasses import dataclass


@dataclass(frozen=True)
class ProjectLayout:
    project: str
    local: str
    private: frozenset[str] = frozenset()

    @property
    def required(self) -> tuple[str, ...]:
        return (self.project, "pyproject.toml", "uv.lock")


@dataclass(frozen=True)
class Checkout:
    name: str
    branch: str | None
    commit: str | None
    changed_files: tuple[str, ...]


@dataclass(frozen=True)
class Bundle:
    code_hash: str
    env_hash: str
    size: int
