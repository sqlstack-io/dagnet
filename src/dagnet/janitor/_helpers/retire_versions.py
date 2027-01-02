"""Remove only built versions attested by the server and the configured store."""

import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.parse import unquote
from uuid import UUID

import obstore

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.constants import DEFAULT_SNAPSHOT, KEEP, TRANSIENT
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest, Reservation
from dagnet.janitor._helpers.execute import _delete
from dagnet.janitor.models import Candidate
from dagnet.janitor.types import Action


def retire_versions(request: tuple[str, str, str]) -> int:
    """Return the number skipped. Never open a worker index or trust a recorded URI."""
    location, snapshot, records = request
    uri: str = location
    if snapshot == DEFAULT_SNAPSHOT:
        raise ArtifactError("Invalid retirement scope")
    if uri.startswith("file:///"):
        uri = Path(uri.removeprefix("file://")).resolve(strict=True).as_uri()
    elif not uri.startswith("s3://") or uri != unquote(uri):
        raise ArtifactError("Invalid retirement scope")
    skipped: int = 0
    with TemporaryDirectory() as temp:
        store: BlobStore = BlobStore(
            uri=uri, cache=Path(temp), database=Path(temp) / "index.db"
        )
        identity: str = hashlib.sha256(store.uri.encode()).hexdigest()
        for row in json.loads(records):
            if row["store_hash"] != identity:
                skipped += 1
                continue
            try:
                _remove(store=store, snapshot=snapshot, row=row)
            except (ArtifactError, ValueError, FileNotFoundError):
                skipped += 1
    return skipped


def _remove(*, store: BlobStore, snapshot: str, row: dict[str, str]) -> None:
    prefix: str = row["requested_version"]
    run: UUID = UUID(prefix.rpartition("/v=")[2])
    if not any(
        prefix
        == version_prefix(
            ArtifactVersion(row["node_name"], run, retention, snapshot=snapshot)
        )
        for retention in (KEEP, TRANSIENT)
    ):
        raise ArtifactError("Unexpected retirement path")
    digest: str = row["digest"]
    folder: Path | None = None
    if store.uri.startswith("file://"):
        folder = Path(unquote(store.uri.removeprefix("file://"))) / prefix
        if folder.resolve() != folder:
            raise ArtifactError("Linked retirement path")
    with store.protect(prefix):
        claim: Reservation | None = store.reservation(prefix)
        if claim is None:
            try:
                obstore.head(store.backend, f"{prefix}/_manifest.json")
            except FileNotFoundError:
                return
            raise ArtifactError("Missing reservation")
        try:
            manifest: Manifest = store.manifest(prefix)
        except FileNotFoundError:
            if claim.deleted_digest != digest:
                raise
            action: Action = Action.FINISH_DELETE
        else:
            if manifest.version != claim.version or manifest.digest != digest:
                raise ArtifactError("Version evidence changed")
            if folder is not None:
                for payload in manifest.files:
                    path: Path = folder / payload.name
                    if path.resolve() != path or not path.is_relative_to(folder):
                        raise ArtifactError("Linked payload path")
            action = (
                Action.DELETE_ARCHIVED
                if store.archive_marker(manifest)
                else Action.DELETE_TRANSIENT
            )
        _delete(store=store, candidate=Candidate(prefix, action, digest, None, None))
        if store.pinned(prefix):
            obstore.delete(store.backend, f"{prefix}/_PINNED.json")
