"""Stream files through the Rust object_store bindings."""

import hashlib
import os
import re
import tempfile
from collections.abc import Iterator
from contextlib import contextmanager, suppress
from datetime import UTC, datetime
from pathlib import Path
from urllib.parse import unquote
from uuid import UUID

import obstore
from obstore.exceptions import AlreadyExistsError
from obstore.store import LocalStore, S3Store

from dagnet.artifacts._helpers.chunks import chunks
from dagnet.artifacts.classes.artifact_index import ArtifactIndex
from dagnet.artifacts.constants import CHUNK_SIZE, SNAPSHOT_KEY
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import (
    ArchiveMarker,
    ArtifactVersion,
    IncompleteUpload,
    Manifest,
    Payload,
    Reservation,
)


class BlobStore:
    def __init__(self, *, uri: str, cache: Path, database: Path) -> None:
        self.uri = uri.rstrip("/")
        self.upload_owner: UUID | None = None
        self.pending_manifest: Manifest | None = None
        self.cache = cache
        if self.uri.startswith("file://"):
            self.backend = LocalStore(
                Path(unquote(self.uri.removeprefix("file://"))), mkdir=True
            )
        elif self.uri.startswith("s3://"):
            self.backend = S3Store.from_url(self.uri)
        else:
            raise ArtifactError("Expected a file:// or s3:// artifact store")
        self.index = ArtifactIndex(database=database, base=self.uri)

    def pin(self, version: ArtifactVersion) -> None:
        prefix: str = version_prefix(version)
        with self.index.transaction():
            with self.protect(prefix):
                manifest: Manifest = self.manifest(prefix)
                if manifest.version != version:
                    raise ArtifactError(f"Manifest does not match version: {prefix}")
                obstore.put(self.backend, f"{prefix}/_PINNED.json", b"{}")

    @contextmanager
    def protect(self, prefix: str) -> Iterator[None]:
        """Serialize pin and cleanup decisions across independent control databases."""
        key: str = f"{prefix}/_CLEANING.json"
        try:
            obstore.put(self.backend, key, b"{}", mode="create")
        except AlreadyExistsError as error:
            raise ArtifactError(
                f"Artifact already under maintenance: {prefix}"
            ) from error
        try:
            yield
        finally:
            with suppress(FileNotFoundError):
                obstore.delete(self.backend, key)

    def pinned(self, prefix: str) -> bool:
        try:
            obstore.head(self.backend, f"{prefix}/_PINNED.json")
        except FileNotFoundError:
            return False
        return True

    def reservation(self, prefix: str) -> Reservation | None:
        try:
            raw: bytes = bytes(
                obstore.get(self.backend, f"{prefix}/_VERSION.json").bytes()
            )
        except FileNotFoundError:
            return None
        claim: Reservation = Reservation.model_validate_json(raw)
        if version_prefix(claim.version) != prefix:
            raise ArtifactError(f"Reservation mismatch: {prefix}")
        return claim

    def commit_manifest(self, manifest: Manifest) -> None:
        """A sized child returns the manifest to the worker holding its upload lock."""
        if self.upload_owner is not None:
            self.pending_manifest = manifest
            return
        prefix: str = version_prefix(manifest.version)
        obstore.put(
            self.backend,
            f"{prefix}/_manifest.json",
            manifest.model_dump_json(exclude_defaults=True).encode(),
            mode="create",
        )
        self.index.record(manifest=manifest)

    def manifest(self, prefix: str) -> Manifest:
        manifest: Manifest = Manifest.model_validate_json(
            bytes(obstore.get(self.backend, f"{prefix}/_manifest.json").bytes())
        )
        if version_prefix(manifest.version) != prefix:
            raise ArtifactError(f"Manifest does not match location: {prefix}")
        return manifest

    def archive_marker(self, manifest: Manifest) -> ArchiveMarker | None:
        prefix: str = version_prefix(manifest.version)
        try:
            raw: bytes = bytes(
                obstore.get(self.backend, f"{prefix}/_ARCHIVED.json").bytes()
            )
        except FileNotFoundError:
            return None
        marker: ArchiveMarker = ArchiveMarker.model_validate_json(raw)
        if (
            marker.asset != manifest.version.asset
            or marker.run_id != manifest.version.run_id
            or marker.delete_after <= marker.archived_at
        ):
            raise ArtifactError(f"Invalid archive marker: {prefix}")
        return marker

    def rebuild_index(self) -> int:
        return self.scan()[0]

    def scan(self) -> tuple[int, list[IncompleteUpload]]:
        count: int = 0
        reservations: dict[str, datetime] = {}
        published: set[str] = set()
        for batch in obstore.list(self.backend):
            for entry in batch:
                path: str = entry["path"]
                if not path.startswith(f"{SNAPSHOT_KEY}="):
                    continue
                prefix: str = path.rsplit("/", 1)[0]
                if path.endswith("/_VERSION.json"):
                    reservations[prefix] = entry["last_modified"]
                if not path.endswith("/_manifest.json"):
                    continue
                published.add(prefix)
                manifest: Manifest = self.manifest(prefix)
                marker: ArchiveMarker | None = self.archive_marker(manifest)
                self.index.record(
                    manifest=manifest,
                    archived_at=marker.archived_at if marker else None,
                )
                count += 1
        incomplete: list[IncompleteUpload] = []
        for prefix in sorted(reservations.keys() - published):
            claim: Reservation | None = self.reservation(prefix)
            if claim is None or claim.deleted_digest is not None:
                continue
            with self.index.transaction() as db:
                if db.execute(
                    "SELECT 1 FROM dgn_artifacts WHERE base=? AND prefix=? AND owner=?",
                    (self.uri, prefix, str(claim.owner)),
                ).fetchone():
                    continue
            names: set[str] = {f"{prefix}/{name}" for name in claim.files}
            size: int = 0
            for batch in obstore.list(self.backend, prefix=prefix):
                size += sum(obj["size"] for obj in batch if obj["path"] in names)
            age: int = int((datetime.now(UTC) - reservations[prefix]).total_seconds())
            incomplete.append(
                IncompleteUpload(prefix, str(claim.version.run_id), max(0, age), size)
            )
        return count, incomplete

    def upload(self, *, prefix: str, name: str, source: Path) -> Payload:
        digest: hashlib._Hash = hashlib.sha256()

        with source.open("rb") as stream:
            obstore.put(
                self.backend,
                f"{prefix}/{name}",
                chunks(stream=stream, consume=digest.update),
                use_multipart=os.fstat(stream.fileno()).st_size > CHUNK_SIZE,
                chunk_size=CHUNK_SIZE,
                max_concurrency=2,
            )
            return Payload(name=name, size=stream.tell(), sha256=digest.hexdigest())

    def fetch(self, *, prefix: str, payload: Payload) -> Path:
        if not re.fullmatch(r"[0-9a-f]{64}", payload.sha256):
            raise ArtifactError("Invalid artifact checksum")
        self.cache.mkdir(parents=True, exist_ok=True)
        cached: Path = self.cache / payload.sha256
        if cached.is_file() and cached.stat().st_size == payload.size:
            with cached.open("rb") as stream:
                if hashlib.file_digest(stream, "sha256").hexdigest() == payload.sha256:
                    return cached
        with tempfile.TemporaryDirectory(dir=self.cache) as directory:
            staging: Path = Path(directory) / "download"
            digest: hashlib._Hash = hashlib.sha256()
            with staging.open("wb") as stream:
                for chunk in obstore.get(self.backend, f"{prefix}/{payload.name}"):
                    digest.update(chunk)
                    stream.write(chunk)
            if (
                staging.stat().st_size != payload.size
                or digest.hexdigest() != payload.sha256
            ):
                raise ArtifactError(f"Corrupt artifact: {payload.name}")
            os.replace(staging, cached)
        return cached
