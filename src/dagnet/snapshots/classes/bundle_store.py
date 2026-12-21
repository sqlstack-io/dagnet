"""Keep project archives outside the control database and immutable by digest."""

import hashlib
import re
from pathlib import Path
from tempfile import TemporaryDirectory

import obstore
from obstore.exceptions import AlreadyExistsError
from obstore.store import S3Store

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.models import Payload
from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.models import Bundle


class BundleStore:
    def __init__(self, store: BlobStore) -> None:
        self.store = store
        self.backend = (
            S3Store.from_url(store.uri, config={"checksum_algorithm": "SHA256"})
            if isinstance(store.backend, S3Store)
            else store.backend
        )

    def check(self, *, bundle: Bundle, etag: str | None = None) -> str | None:
        try:
            meta: dict = obstore.head(self.backend, _key(bundle))
        except FileNotFoundError:
            return None
        if (
            meta["size"] != bundle.size
            or not meta["e_tag"]
            or (etag and meta["e_tag"] != etag)
        ):
            raise SnapshotError(f"Bundle integrity check failed for {bundle.code_hash}")
        return meta["e_tag"]

    def put(self, *, bundle: Bundle, source: Path) -> str:
        existing: str | None = self.check(bundle=bundle)
        if existing:
            return existing
        with source.open("rb") as stream:
            if (
                source.stat().st_size != bundle.size
                or hashlib.file_digest(stream, "sha256").hexdigest() != bundle.code_hash
            ):
                raise SnapshotError("Bundle changed before upload")
            stream.seek(0)
            try:
                result: dict = obstore.put(
                    self.backend,
                    _key(bundle),
                    stream,
                    mode="create",
                    use_multipart=False,
                )
            except AlreadyExistsError:
                result = {}
        etag: str | None = self.check(bundle=bundle, etag=result.get("e_tag"))
        if not etag:
            raise SnapshotError("Bundle missing after upload")
        return etag

    def fetch(self, bundle: Bundle) -> Path:
        return self.store.fetch(
            prefix="bundles",
            payload=Payload(_key(bundle).split("/")[1], bundle.size, bundle.code_hash),
        )

    def retire(self, object_ref: tuple[str, str, int, str]) -> None:
        uri, digest, size, etag = object_ref
        bundle: Bundle = Bundle(digest, "", size)
        if uri != f"{self.store.uri}/{_key(bundle)}":
            raise SnapshotError("Retired bundle belongs to a different store")
        if self.check(bundle=bundle, etag=etag):
            obstore.delete(self.backend, _key(bundle))

    def receive(self, upload: tuple[str, int, bytes | None]) -> tuple[str, str] | None:
        digest, size, body = upload
        bundle: Bundle = Bundle(digest, "", size)
        if body is None:
            etag: str | None = self.check(bundle=bundle)
        else:
            with TemporaryDirectory() as directory:
                source: Path = Path(directory) / "upload"
                source.write_bytes(body)
                etag = self.put(bundle=bundle, source=source)
        return (f"{self.store.uri}/{_key(bundle)}", etag) if etag else None


def _key(bundle: Bundle) -> str:
    if not re.fullmatch(r"[0-9a-f]{64}", bundle.code_hash):
        raise SnapshotError("Invalid bundle digest")
    return f"bundles/{bundle.code_hash}.tar.zst"
