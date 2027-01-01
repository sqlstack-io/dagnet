"""Bind a publication before dispatch, even on a worker with an empty index."""

from datetime import datetime

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.engine.main._available import available
from dagnet.engine.main._discover_versions import discover_versions


def outside_input(
    *, store: BlobStore, source: ArtifactVersion, exact: bool
) -> ArtifactVersion | None:
    prefix: str = version_prefix(source)
    if not exact:
        known: dict[str, str] = discover_versions(store=store, prefix=prefix)
        if not known:
            return None
        prefix = max(known, key=lambda key: (datetime.fromisoformat(known[key]), key))
    try:
        bound: Manifest = store.manifest(prefix)
        if not available(store=store, manifest=bound):
            return None
    except FileNotFoundError:
        return None
    return bound.version
