"""Verify the publication itself, even when a local download survives."""

import hashlib
from datetime import UTC, datetime

import obstore

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import Manifest
from dagnet.runtime.asset_io.constants import WINNERS
from dagnet.runtime.asset_io.main.item_versions import item_versions


def available(*, store: BlobStore, manifest: Manifest) -> bool:
    if store.archive_marker(manifest) is not None or (
        manifest.expires_at is not None and manifest.expires_at <= datetime.now(UTC)
    ):
        return False
    prefix: str = version_prefix(manifest.version)
    for file in manifest.files:
        digest: hashlib._Hash = hashlib.sha256()
        size: int = 0
        for chunk in obstore.get(store.backend, f"{prefix}/{file.name}"):
            digest.update(chunk)
            size += len(chunk)
        if size != file.size or digest.hexdigest() != file.sha256:
            raise ArtifactError(f"Corrupt upstream asset '{manifest.version.asset}'")
    if manifest.codec == WINNERS:
        return all(available(store=store, manifest=item) for item in item_versions(store=store, version=manifest.version))
    return True
