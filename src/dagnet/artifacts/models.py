"""Immutable metadata for a version of an asset."""

from dataclasses import dataclass
from uuid import UUID


@dataclass(frozen=True)
class ArtifactVersion:
    asset: str
    run_id: UUID
    retention: str = "keep"
    partition: tuple[tuple[str, str], ...] = ()
    item: str | None = None


@dataclass(frozen=True)
class Payload:
    name: str
    size: int
    sha256: str
