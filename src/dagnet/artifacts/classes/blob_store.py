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
from dagnet.artifacts.constants import CHUNK_SIZE
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.models import Payload


class BlobStore:
    def __init__(self, *, uri: str, cache: Path) -> None:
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
