"""Bind a result to the input versions, fields and history windows it observed."""

from __future__ import annotations

import hashlib
import json
from collections.abc import Mapping
from dataclasses import replace
from datetime import datetime
from uuid import UUID

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.constants import DEFAULT_SNAPSHOT
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.engine.constants import HISTORY_READ, PAYLOAD_READ, VERSION_READ
from dagnet.engine.main._available import available
from dagnet.engine.main._result_history import result_history
from dagnet.python_nodes.models import Discovered
from dagnet.runtime.asset_io.constants import HANDLE
from dagnet.runtime.asset_io.main.load_input import load_input


class InputReads:
    def __init__(self) -> None:
        self.requests: dict[str, dict] = {}
        self.reusable = True

    def attempt(self, number: int) -> None:
        if number > 1:
            self.reusable = False

    def items(self, *, store: BlobStore, source: ArtifactVersion) -> Discovered:
        self.observe(store.manifest(version_prefix(source)))
        batch: object = load_input(store=store, version=source)
        if not isinstance(batch, Discovered):
            raise ArtifactError(f"Expected Discovered from {source.asset}")
        return batch

    def include(self, observed: InputReads) -> None:
        for request, row in observed.requests.items():
            if self.requests.setdefault(request, row) != row:
                self.reusable = False
        self.reusable &= observed.reusable

    def accept(self, *, requests: dict[str, dict], reusable: bool, inputs: Mapping[str, ArtifactVersion]) -> None:
        for row in requests.values():
            source: ArtifactVersion | None = inputs.get(row["input_name"])
            if source is None or row["input_version"] != version_prefix(source):
                raise ArtifactError("Asset reported an unbound input version")
        self.requests = requests
        self.reusable = reusable

    def observe(self, manifest: Manifest) -> dict:
        name: str = manifest.version.asset
        row: dict = self._binding(manifest)
        previous: dict = self.requests.setdefault(name, row)
        if previous["input_version"] != row["input_version"] or previous["digest"] != row["digest"]:
            self.reusable = False
        return previous

    @staticmethod
    def _binding(manifest: Manifest) -> dict:
        return {
            "input_kind": "asset",
            "input_name": manifest.version.asset,
            "input_version": version_prefix(manifest.version),
            "source_run_id": str(manifest.version.run_id),
            "digest": manifest.digest,
            "read_mode": VERSION_READ if manifest.codec == HANDLE else PAYLOAD_READ,
            "evidence_json": {"committed_at": manifest.committed_at.isoformat()},
        }

    def history(
        self, *, store: BlobStore, source: ArtifactVersion, limit: int, pinned: bool
    ) -> tuple[Manifest, ...]:
        first: Manifest = store.manifest(version_prefix(source))
        versions: tuple[Manifest, ...] = (first,) + result_history(
            store=store, source=source, limit=limit - 1,
            before=first.committed_at, include_earlier_ties=not pinned,
        )
        row: dict = self._binding(first)
        row["read_mode"] = HISTORY_READ
        sequence: list = [
            (version_prefix(item.version), item.committed_at.isoformat(), item.digest)
            for item in versions
        ]
        row["evidence_json"] = {
            "limit": limit, "pinned": pinned, "count": len(versions),
            "sequence": hashlib.sha256(json.dumps(sequence).encode()).hexdigest(),
        }
        key: str = f"{source.asset}:history:{limit}:{int(pinned)}"
        if self.requests.setdefault(key, row) != row:
            self.reusable = False
        return versions

    def matches(
        self, *, store: BlobStore, inputs: Mapping[str, ArtifactVersion],
        recorded: dict[str, dict], pinned: bool,
    ) -> bool:
        for key, row in recorded.items():
            name: str = row["input_name"]
            if name not in inputs:
                return False
            source: ArtifactVersion = inputs[name]
            mode: str = row["read_mode"]
            if mode == HISTORY_READ:
                limit: int = row["evidence_json"]["limit"]
                if type(limit) is not int or limit < 1:
                    return False
                versions: tuple[Manifest, ...] = self.history(store=store, source=source, limit=limit, pinned=pinned)
                if self.requests.get(key) != row or not all(available(store=store, manifest=item) for item in versions):
                    return False
            elif mode in (PAYLOAD_READ, VERSION_READ) and name == key:
                actual: dict = self.observe(store.manifest(version_prefix(source)))
                if mode == VERSION_READ:
                    actual["read_mode"] = mode
                    if actual != row:
                        return False
                elif not self._payload_matches(row=row, actual=actual, source=source):
                    return False
            else:
                return False
        return self.reusable

    @staticmethod
    def _payload_matches(*, row: dict, actual: dict, source: ArtifactVersion) -> bool:
        if row["input_kind"] != actual["input_kind"] or not isinstance(row["input_version"], str):
            return False
        evidence: dict = row["evidence_json"]
        if not isinstance(evidence, dict) or datetime.fromisoformat(evidence["committed_at"]).tzinfo is None:
            return False
        if actual["read_mode"] != PAYLOAD_READ or actual["digest"] != row["digest"]:
            return False
        run: UUID = UUID(row["source_run_id"])
        return any(
            row["input_version"] == version_prefix(replace(source, run_id=run, snapshot=snapshot))
            for snapshot in (source.snapshot, DEFAULT_SNAPSHOT)
        )
