"""Immutable metadata for a version of an asset."""

import hashlib
import json
from dataclasses import asdict, dataclass
from uuid import UUID

from pydantic import AwareDatetime, BaseModel


@dataclass(frozen=True)
class ArtifactVersion:
    asset: str
    run_id: UUID
    retention: str = "keep"
    partition: tuple[tuple[str, str], ...] = ()
    item: str | None = None
    snapshot: str = "default"
    claim: UUID | None = None


@dataclass(frozen=True)
class Payload:
    name: str
    size: int
    sha256: str


class Reservation(BaseModel, frozen=True, extra="forbid"):
    owner: UUID
    version: ArtifactVersion
    files: tuple[str, ...]
    deleted_digest: str | None = None


@dataclass(frozen=True)
class IncompleteUpload:
    prefix: str
    run_id: str
    age_seconds: int
    size_bytes: int


class ArchiveMarker(BaseModel, frozen=True, extra="forbid"):
    asset: str
    run_id: UUID
    archived_at: AwareDatetime
    delete_after: AwareDatetime


class Manifest(BaseModel, frozen=True, extra="forbid"):
    version: ArtifactVersion
    committed_at: AwareDatetime
    expires_at: AwareDatetime | None
    codec: str
    directory: bool
    files: tuple[Payload, ...]
    metadata: dict[str, object] = {}
    materialized: bool | None = None
    mapping_hash: str | None = None

    @property
    def digest(self) -> str:
        if self.mapping_hash is None:
            return self.content_digest
        return hashlib.sha256(f"{self.content_digest}\n{self.mapping_hash}".encode()).hexdigest()

    @property
    def content_digest(self) -> str:
        parts: list[object] = [
            self.codec,
            self.directory,
            [asdict(file) for file in self.files],
        ]
        if self.metadata or self.materialized is not None:
            parts.extend((self.metadata, self.materialized))
        content: bytes = json.dumps(parts, sort_keys=True, allow_nan=False).encode()
        return hashlib.sha256(content).hexdigest()
