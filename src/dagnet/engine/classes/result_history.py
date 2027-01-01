"""Read scoped producer evidence and commit a local result with its complete read set."""

import hashlib
import json
from collections.abc import Iterator
from datetime import datetime
from sqlite3 import Row
from uuid import UUID, uuid5

from dagnet._native import LocalResults
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.constants import DEFAULT_SNAPSHOT
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest


class ResultHistory:
    def __init__(self, *, store: BlobStore, target: str, reuse: bool) -> None:
        self.store = store
        self.reuse = reuse
        self.target = target
        self.store_hash = hashlib.sha256(store.uri.encode()).hexdigest()
        with store.index.connection_lock:
            LocalResults(store.index.database.resolve())

    def producer(self, source: ArtifactVersion) -> str | None:
        prefix: str = version_prefix(source)
        manifest: Manifest = self.store.manifest(prefix)
        with self.store.index.transaction() as db:
            row: Row | None = db.execute(
                """SELECT f.version_hash,r.committed_at FROM dgn_node_results r
                   JOIN dgn_fingerprints f USING(execution_id)
                   WHERE location_id IS NULL AND target=? AND store_hash=? AND requested_version=?
                     AND status='built' AND digest=? AND node_type='asset' AND node_name=?""",
                (self.target, self.store_hash, prefix, manifest.digest, source.asset),
            ).fetchone()
        if row is None or datetime.fromisoformat(row["committed_at"]) != manifest.committed_at:
            return None
        return row["version_hash"]

    def candidates(self, *, version: ArtifactVersion, key: str, graph: str) -> Iterator[dict]:
        for snapshot in dict.fromkeys((version.snapshot, DEFAULT_SNAPSHOT)):
            with self.store.index.transaction() as db:
                rows: list[Row] = db.execute(
                    """SELECT r.execution_id,r.source_version,r.digest,r.committed_at
                       FROM dgn_node_results r JOIN dgn_fingerprints f USING(execution_id)
                       WHERE location_id IS NULL AND target=? AND store_hash=? AND snapshot_name=?
                         AND cache_key=? AND status='built' AND f.version_hash=?
                         AND node_type='asset' AND node_name=? AND partition_key=? AND item_key IS ?
                       ORDER BY committed_at DESC, execution_id DESC""",
                    (self.target, self.store_hash, snapshot, key, graph, version.asset,
                     json.dumps(version.partition), version.item),
                ).fetchall()
            for row in rows:
                with self.store.index.transaction() as db:
                    reads: list[Row] = db.execute(
                        """SELECT input_count,request_key,input_kind,input_name,input_version,source_run_id,
                                  read_mode,digest,evidence_json FROM dgn_consumption
                           WHERE execution_id=? AND phase='committed' AND version_hash=?""",
                        (row["execution_id"], graph),
                    ).fetchall()
                if not reads or any(item["input_count"] != len(reads) - int(not item["request_key"]) for item in reads):
                    continue
                inputs: dict = {}
                for item in reads:
                    if item["request_key"]:
                        data: dict = dict(item)
                        del data["input_count"]
                        try:
                            data["evidence_json"] = json.loads(data["evidence_json"])
                        except (TypeError, ValueError):
                            break
                        inputs[data.pop("request_key")] = data
                else:
                    yield {**dict(row), "inputs": inputs}

    def record(
        self, *, version: ArtifactVersion, key: str | None, manifest: Manifest | None = None,
        outcome: dict, inputs: dict, reason: str,
    ) -> None:
        prefix: str = version_prefix(version)
        if manifest is None:
            manifest = self.store.manifest(prefix)
        execution: UUID = uuid5(version.run_id, json.dumps([self.target, self.store_hash, prefix]))
        receipt: str = json.dumps({
            "execution_id": str(execution), "run_id": str(version.run_id),
            "target": self.target, "store_hash": self.store_hash,
            "snapshot_name": version.snapshot, "node_type": "asset", "node_name": version.asset,
            "partition_key": json.dumps(version.partition), "item_key": version.item,
            "requested_version": prefix, "materialized": manifest.materialized is not False,
            "committed_at": manifest.committed_at.isoformat(), "digest": manifest.digest,
            "cache_key": key, "reason": reason, "outcome": outcome, "inputs": inputs,
        })
        with self.store.index.connection_lock:
            LocalResults(self.store.index.database.resolve()).append(receipt)
