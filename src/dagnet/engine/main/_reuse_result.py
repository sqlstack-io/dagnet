"""Check stored results against the live store before handing off a version."""

from datetime import UTC, datetime
from sqlite3 import Row

import obstore

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.models import ArtifactVersion, Manifest


def reuse_result(
    *, store: BlobStore, requested: str, cache_key: str
) -> ArtifactVersion | None:
    with store.index.transaction() as db:
        rows: list[Row] = db.execute(
            """
            SELECT r.source, r.digest FROM dgn_asset_results r
            JOIN dgn_artifacts a ON a.base=r.base AND a.prefix=r.source
            WHERE r.base=? AND r.cache_key=? AND r.cached=0 AND a.status='committed'
            ORDER BY a.committed_at DESC
            """,
            (store.uri, cache_key),
        ).fetchall()
    for row in rows:
        prefix: str = row["source"]
        try:
            manifest: Manifest = store.manifest(prefix)
            if (
                manifest.digest != row["digest"]
                or store.archive_marker(manifest) is not None
            ):
                continue
            if any(
                obstore.head(store.backend, f"{prefix}/{file.name}")["size"]
                != file.size
                for file in manifest.files
            ):
                continue
        except FileNotFoundError:
            continue
        with store.index.transaction() as db:
            if manifest.expires_at is not None and manifest.expires_at <= datetime.now(
                UTC
            ):
                continue
            if db.execute(
                """
                INSERT INTO dgn_asset_results(base,requested,source,cache_key,digest,cached)
                SELECT base,?,prefix,?,digest,1 FROM dgn_artifacts
                WHERE base=? AND prefix=? AND digest=? AND status='committed'
                """,
                (requested, cache_key, store.uri, prefix, row["digest"]),
            ).rowcount:
                return manifest.version
    return None
