"""Read scoped producer evidence and commit a local result with its complete read set."""

import hashlib
import json
import sys
from collections.abc import Callable, Iterator
from datetime import datetime
from sqlite3 import Row
from uuid import UUID, uuid5

from dagnet._native import LocalResults
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.constants import DEFAULT_SNAPSHOT
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest


class ResultHistory:
    def __init__(self, *, store: BlobStore, target: str, reuse: dict[str, str],
                 exchange: Callable[..., object] | None = None) -> None:
        self.store = store
        self.reuse = reuse
        self.target = target
        self.store_hash = hashlib.sha256(store.uri.encode()).hexdigest()
        self.exchange = exchange
        if exchange is None:
            with store.index.connection_lock:
                LocalResults(store.index.database.resolve())

    def producers(self, *, child: str, sources: dict[str, ArtifactVersion]) -> dict[str, str]:
        if self.exchange is None:
            return {name: value for name, source in sources.items() if (value := self.producer(source))}
        paths: dict[str, str] = {name: version_prefix(source) for name, source in sources.items()}
        manifests: dict[str, Manifest] = {name: self.store.manifest(path) for name, path in paths.items()}
        rows: object = self.exchange(name=child, operation="parents", body={
            "store_hash": self.store_hash,
            "parents": {name: {"version": path, "digest": manifests[name].digest} for name, path in paths.items()},
        })
        if not isinstance(rows, dict):
            raise ArtifactError("Invalid producer response")
        return {name: row["version_hash"] for name, row in rows.items()
                if row["version_hash"] and datetime.fromisoformat(row["committed_at"]) == manifests[name].committed_at}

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
        if self.exchange is not None:
            response: object = self.exchange(name=version.asset, operation="item_candidates" if version.claim else "candidates", body={
                "store_hash": self.store_hash, "cache_key": key, "graph": graph,
                **({"claim": str(version.claim), "item_key": version.item} if version.claim else {}),
            })
            if not isinstance(response, list):
                raise ArtifactError("Invalid candidate response")
            for candidate in response:
                yield from self._validated(row=candidate, reads=candidate.pop("reads"))
            return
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
                yield from self._validated(row=dict(row), reads=[dict(item) for item in reads])

    def _validated(self, *, row: dict, reads: list[dict]) -> Iterator[dict]:
        if not reads or any(item["input_count"] != len(reads) - int(not item["request_key"]) for item in reads):
            return
        inputs: dict = {}
        for data in reads:
            if data["request_key"]:
                del data["input_count"]
                try:
                    if isinstance(data["evidence_json"], str):
                        data["evidence_json"] = json.loads(data["evidence_json"])
                    if self.exchange is not None:
                        data["source_run_id"] = str(UUID(data["input_version"].rsplit("/v=", 1)[1]))
                except (TypeError, ValueError, IndexError, AttributeError):
                    return
                inputs[data.pop("request_key")] = data
        yield {**row, "inputs": inputs}

    def record(
        self, *, version: ArtifactVersion, key: str | None, manifest: Manifest | None = None,
        outcome: dict, inputs: dict, reason: str,
    ) -> None:
        prefix: str = version_prefix(version)
        if manifest is None:
            manifest = self.store.manifest(prefix)
        execution: UUID = uuid5(version.run_id, json.dumps([self.target, self.store_hash, prefix]))
        receipt: dict = {
            "execution_id": str(execution), "run_id": str(version.run_id),
            "target": self.target, "store_hash": self.store_hash,
            "snapshot_name": version.snapshot, "node_type": "asset", "node_name": version.asset,
            "partition_key": json.dumps(version.partition), "item_key": version.item,
            "requested_version": prefix, "materialized": manifest.materialized is not False,
            "committed_at": manifest.committed_at.isoformat(), "digest": manifest.digest,
            "cache_key": key, "reason": reason, "outcome": outcome, "inputs": inputs,
        }
        source: str = str(manifest.version.run_id)
        runs: dict = {k: v["source_run_id"] for k, v in inputs.items()}
        if self.exchange is not None:
            if version.claim:
                receipt["claim"] = str(version.claim)
            answer: object = self.exchange(name=version.asset, operation="record_item" if version.claim else "record", body=receipt)
            if not isinstance(answer, dict) or not answer.get("source_run_id"):
                raise ArtifactError("Result was not recorded")
            source = answer["source_run_id"]
            runs = answer["inputs"]
        else:
            with self.store.index.connection_lock:
                LocalResults(self.store.index.database.resolve()).append(json.dumps(receipt))
        if manifest.version != version:
            print(f"{version.asset} reused from run {source} ({reason}), {version_prefix(manifest.version)} at {manifest.committed_at.isoformat()}", file=sys.stderr)
        for name, read in inputs.items():
            if runs[name] != source or manifest.version != version:
                when: str = read["evidence_json"].get("committed_at", "")
                print(f"{version.asset} read {name} from run {runs[name] or 'unknown'}, {read['input_version']} {when}".rstrip(), file=sys.stderr)
