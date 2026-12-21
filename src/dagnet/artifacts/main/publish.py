"""Reserve a version before uploading, then publish its manifest last."""

from datetime import UTC, datetime, timedelta
from pathlib import Path

import obstore

from dagnet.artifacts._helpers.sources import sources
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.constants import KEEP, TRANSIENT
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest, Payload, Reservation


def publish(
    *, store: BlobStore, version: ArtifactVersion, path: Path, codec: str
) -> str:
    """Leave ambiguous manifest writes for reconciliation: readers may already see them."""
    prefix: str = version_prefix(version)
    files: dict[str, Path] = sources(path)
    now: datetime = datetime.now(UTC)
    expires_at: datetime | None = _expiry(version=version, now=now)
    claim: str = f"{prefix}/_VERSION.json"
    metadata: Reservation = Reservation(version=version, files=tuple(files))
    obstore.put(
        store.backend, claim, metadata.model_dump_json().encode(), mode="create"
    )
    try:
        store.index.begin(prefix)
    except BaseException:
        obstore.delete(store.backend, claim)
        raise
    uploaded: list[Payload] = []
    try:
        for name, source in files.items():
            uploaded.append(store.upload(prefix=prefix, name=name, source=source))
    except BaseException:
        for payload in uploaded:
            obstore.delete(store.backend, f"{prefix}/{payload.name}")
        obstore.delete(store.backend, claim)
        store.index.abandon(prefix)
        raise
    manifest: Manifest = Manifest(
        version=version,
        committed_at=datetime.now(UTC),
        expires_at=expires_at,
        codec=codec,
        directory=path.is_dir(),
        files=tuple(uploaded),
    )
    obstore.put(
        store.backend,
        f"{prefix}/_manifest.json",
        manifest.model_dump_json().encode(),
        mode="create",
    )
    store.index.record(manifest=manifest)
    return f"{store.uri}/{prefix}"


def _expiry(*, version: ArtifactVersion, now: datetime) -> datetime | None:
    if version.retention == KEEP:
        return None
    days: int = 1 if version.retention == TRANSIENT else int(version.retention[:-1])
    return now + timedelta(days=days)
