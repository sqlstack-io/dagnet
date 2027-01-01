"""Bind a result to the input versions, fields and history windows it observed."""

import hashlib
import json
from collections.abc import Mapping

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.engine.constants import HISTORY_READ, PAYLOAD_READ, VERSION_READ
from dagnet.engine.main._result_history import result_history
from dagnet.runtime.asset_io.constants import HANDLE


class InputReads:
    def __init__(self) -> None:
        self.requests: dict[str, dict] = {}
        self.reusable = True

    def attempt(self, number: int) -> None:
        if number > 1:
            self.reusable = False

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
            "digest": manifest.digest,
            "read_mode": VERSION_READ if manifest.codec == HANDLE else PAYLOAD_READ,
            "evidence_json": {"committed_at": manifest.committed_at.isoformat()},
        }

    def history(
        self, *, store: BlobStore, source: ArtifactVersion, limit: int, pinned: bool
    ) -> tuple[Manifest, ...]:
        first: Manifest = store.manifest(version_prefix(source))
        versions: tuple[Manifest, ...] = ((first,) if pinned else ()) + result_history(
            store=store, source=source, limit=limit - int(pinned),
            before=first.committed_at if pinned else None,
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
                self.history(store=store, source=source, limit=limit, pinned=pinned)
                if self.requests.get(key) != row:
                    return False
            elif mode in (PAYLOAD_READ, VERSION_READ) and name == key:
                actual: dict = self.observe(store.manifest(version_prefix(source)))
                if mode == VERSION_READ:
                    actual["read_mode"] = mode
                    if actual != row:
                        return False
                elif actual["read_mode"] != mode or actual["digest"] != row["digest"]:
                    return False
            else:
                return False
        return self.reusable
