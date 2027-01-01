"""Resolve committed versions for history and soft-skipped inputs."""

from datetime import datetime

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.engine.main._discover_versions import discover_versions


def result_history(
    *,
    store: BlobStore,
    source: ArtifactVersion,
    limit: int,
    exact: bool = False,
    before: datetime | None = None,
    include_earlier_ties: bool = False,
) -> tuple[Manifest, ...]:
    prefix: str = version_prefix(source)
    if not limit:
        return ()
    if not exact:
        _ = discover_versions(store=store, prefix=prefix)
    head, _, tail = prefix.partition("/v=")
    pattern: str = prefix if exact else f"{head}/v={'?' * 36}{tail[36:]}"
    with store.index.transaction() as db:
        rows: list[tuple[str]] = db.execute(
            """SELECT prefix FROM dgn_artifacts
               WHERE base=? AND status='committed' AND prefix GLOB ?
                 AND (?3 IS NULL OR committed_at < ?3 OR (committed_at = ?3 AND prefix < ?4))
               ORDER BY committed_at DESC, prefix DESC LIMIT ?""",
            (store.uri, pattern, before.isoformat() if before else None,
             prefix if include_earlier_ties else None, limit),
        ).fetchall()
    try:
        return tuple(store.manifest(key) for (key,) in rows)
    except FileNotFoundError:
        if exact:
            return ()
        raise
