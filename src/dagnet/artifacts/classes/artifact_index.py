"""Index version metadata separately from the payload store and run process caches."""

import sqlite3
from collections.abc import Iterator
from contextlib import closing, contextmanager
from datetime import datetime
from pathlib import Path
from uuid import UUID

from filelock import FileLock, Timeout
from obstore.exceptions import AlreadyExistsError

from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest


class ArtifactIndex:
    def __init__(self, *, database: Path, base: str) -> None:
        self.database = database
        self.base = base
        database.parent.mkdir(parents=True, exist_ok=True)
        with self.transaction() as db:
            db.execute("""
                CREATE TABLE IF NOT EXISTS dgn_artifacts (
                    base TEXT NOT NULL, prefix TEXT NOT NULL, status TEXT NOT NULL,
                    digest TEXT, size INTEGER, format TEXT, committed_at TEXT,
                    expires_at TEXT, archived_at TEXT,
                    owner TEXT,
                    PRIMARY KEY (base, prefix)
                )
            """)
            db.execute("""
                CREATE TABLE IF NOT EXISTS dgn_janitor_audit (
                    base TEXT NOT NULL, prefix TEXT NOT NULL, action TEXT NOT NULL,
                    performed_at TEXT NOT NULL, job TEXT
                )
            """)
            db.execute("""
                CREATE TABLE IF NOT EXISTS dgn_asset_results (
                    base TEXT NOT NULL, requested TEXT NOT NULL, source TEXT NOT NULL,
                    cache_key TEXT, digest TEXT NOT NULL, cached INTEGER NOT NULL,
                    PRIMARY KEY (base, requested)
                )
            """)
            db.execute("""
                CREATE INDEX IF NOT EXISTS dgn_result_lookup
                ON dgn_asset_results(base, cache_key) WHERE cached=0
            """)

    @contextmanager
    def transaction(self) -> Iterator[sqlite3.Connection]:
        with closing(sqlite3.connect(self.database)) as db, db:
            db.row_factory = sqlite3.Row
            db.execute("BEGIN IMMEDIATE")
            yield db

    def upload_lock(self, owner: UUID) -> FileLock:
        return FileLock(self.database.parent / "uploads" / f"{owner}.lock", timeout=0)

    def lost(self, owner: UUID) -> bool:
        try:
            with self.upload_lock(owner):
                return True
        except Timeout:
            return False

    def begin(self, *, prefix: str, owner: UUID) -> None:
        with self.transaction() as db:
            result: sqlite3.Cursor = db.execute(
                "INSERT OR IGNORE INTO dgn_artifacts(base, prefix, status, owner) VALUES (?, ?, 'uploading', ?)",
                (self.base, prefix, str(owner)),
            )
            if not result.rowcount:
                raise AlreadyExistsError(prefix)

    def abandon(self, prefix: str) -> None:
        with self.transaction() as db:
            db.execute(
                "DELETE FROM dgn_artifacts WHERE base=? AND prefix=? AND status='uploading'",
                (self.base, prefix),
            )

    def record_result(self, *, version: ArtifactVersion, key: str | None) -> None:
        with self.transaction() as db:
            db.execute(
                """
                INSERT INTO dgn_asset_results(base,requested,source,cache_key,digest,cached)
                SELECT base,prefix,prefix,?,digest,0 FROM dgn_artifacts WHERE base=? AND prefix=?
                """,
                (key, self.base, version_prefix(version)),
            )

    def record(
        self, *, manifest: Manifest, archived_at: datetime | None = None
    ) -> None:
        with self.transaction() as db:
            db.execute(
                """
                INSERT INTO dgn_artifacts (
                    base, prefix, status, digest, size, format, committed_at, expires_at, archived_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                ON CONFLICT (base, prefix) DO UPDATE SET
                    status=excluded.status, digest=excluded.digest, size=excluded.size, owner=NULL,
                    format=excluded.format, committed_at=excluded.committed_at,
                    expires_at=excluded.expires_at, archived_at=excluded.archived_at
            """,
                (
                    self.base,
                    version_prefix(manifest.version),
                    "archived" if archived_at else "committed",
                    manifest.digest,
                    sum(file.size for file in manifest.files),
                    manifest.codec,
                    manifest.committed_at.isoformat(),
                    manifest.expires_at.isoformat() if manifest.expires_at else None,
                    archived_at.isoformat() if archived_at else None,
                ),
            )
