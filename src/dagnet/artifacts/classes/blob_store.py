"""Stream files through the Rust object_store bindings."""

import hashlib
import os
import re
import tempfile
from pathlib import Path
from urllib.parse import unquote

import obstore
from obstore.store import LocalStore, S3Store

from dagnet.artifacts._helpers.chunks import chunks
from dagnet.artifacts.classes.artifact_index import ArtifactIndex
from dagnet.artifacts.constants import CHUNK_SIZE
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArchiveMarker, Manifest, Payload


class BlobStore:
    def __init__(self, *, uri: str, cache: Path, database: Path) -> None:
        self.uri = uri.rstrip("/")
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
        count: int = 0
        for root in ("artifacts", "transient"):
            for batch in obstore.list(self.backend, prefix=root):
                for entry in batch:
                    path: str = entry["path"]
                    if not path.endswith("/_manifest.json"):
                        continue
                    manifest: Manifest = self.manifest(path.rsplit("/", 1)[0])
                    marker: ArchiveMarker | None = self.archive_marker(manifest)
                    self.index.record(
                        manifest=manifest,
                        archived_at=marker.archived_at if marker else None,
                    )
                    count += 1
        return count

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
