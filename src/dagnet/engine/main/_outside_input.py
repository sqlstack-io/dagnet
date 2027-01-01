"""Bind a publication before dispatch, even on a worker with an empty index."""

from datetime import datetime
from fnmatch import fnmatchcase

import obstore

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.engine.main._available import available


def outside_input(
    *, store: BlobStore, source: ArtifactVersion, exact: bool
) -> ArtifactVersion | None:
    prefix: str = version_prefix(source)
    if not exact:
        head, _, tail = prefix.partition("/v=")
        pattern: str = f"{head}/v={'?' * 36}{tail[36:]}"
        with store.index.transaction() as db:
            known: dict[str, str] = dict(db.execute(
                "SELECT prefix, committed_at FROM dgn_artifacts WHERE base=? AND prefix GLOB ? AND committed_at IS NOT NULL",
                (store.uri, pattern),
            ))
        for batch in obstore.list(store.backend, prefix=head):
            for entry in batch:
                path: str = entry["path"]
                if not fnmatchcase(path, f"{pattern}/_manifest.json"):
                    continue
                key: str = path.rsplit("/", 1)[0]
                if key not in known:
                    manifest: Manifest = store.manifest(key)
                    store.index.record(
                        manifest=manifest,
                        archived_at=marker.archived_at if (marker := store.archive_marker(manifest)) else None,
                    )
                    known[key] = manifest.committed_at.isoformat()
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
