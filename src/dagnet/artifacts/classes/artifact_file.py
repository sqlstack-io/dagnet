"""A local file returned by an asset or an immutable remote payload."""

from __future__ import annotations

from pathlib import Path
from typing import TYPE_CHECKING, BinaryIO

from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.models import Payload

if TYPE_CHECKING:
    from dagnet.artifacts.classes.blob_store import BlobStore


class ArtifactFile:
    def __init__(self, *, source: Path | tuple[BlobStore, str, Payload]) -> None:
        self._source = source

    @classmethod
    def from_path(cls, path: Path) -> ArtifactFile:
        if not path.is_file() or path.is_symlink():
            raise ArtifactError(f"Expected a regular file: {path}")
        return cls(source=path.absolute())

    @property
    def uri(self) -> str:
        if isinstance(self._source, Path):
            return self._source.as_uri()
        store, prefix, payload = self._source
        return f"{store.uri}/{prefix}/{payload.name}"

    def download(self) -> Path:
        if isinstance(self._source, Path):
            return self._source
        store, prefix, payload = self._source
        return store.fetch(prefix=prefix, payload=payload)

    def open(self) -> BinaryIO:
        return self.download().open("rb")
