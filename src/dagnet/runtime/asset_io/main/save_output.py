"""Serialize one task's return value without pickling user objects."""

import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import Any

from dagnet.artifacts.classes.artifact_dir import ArtifactDir
from dagnet.artifacts.classes.artifact_file import ArtifactFile
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.component import component
from dagnet.artifacts.main.publish import publish
from dagnet.artifacts.models import ArtifactVersion
from dagnet.python_nodes.models import Discovered, Item
from dagnet.runtime.asset_io.constants import ARROW, HANDLE, ITEMS, JSON, PANDAS, POLARS


def save_output(
    *,
    store: BlobStore,
    version: ArtifactVersion,
    value: Any,
    metadata: dict[str, object] | None = None,
    materialized: bool | None = None,
) -> str:
    if metadata is not None:
        metadata = json.loads(json.dumps(metadata, allow_nan=False))
    if isinstance(value, (ArtifactDir, ArtifactFile)):
        return publish(
            store=store,
            version=version,
            path=value.download(),
            codec=HANDLE,
            metadata=metadata,
            materialized=materialized,
        )
    with TemporaryDirectory() as scratch:
        codec: str = type(value).__module__.partition(".")[0]
        mapping_hash: str | None = None
        path: Path = Path(scratch) / "data.parquet"
        if codec == POLARS:
            value.write_parquet(path)
        elif codec == PANDAS:
            value.to_parquet(path)
        elif codec == ARROW:
            import pyarrow.parquet as pq

            pq.write_table(value, path)
        else:
            codec = JSON
            if isinstance(value, Discovered):
                codec = ITEMS
                value = _manifest(value)
                mapping: bytes = json.dumps([list(value["items"]), value["max_parallel"]], separators=(",", ":")).encode()
                mapping_hash = hashlib.sha256(mapping).hexdigest()
            path = Path(scratch) / "value.json"
            path.write_text(json.dumps(value, allow_nan=False), encoding="utf-8")
        return publish(
            store=store,
            version=version,
            path=path,
            codec=codec,
            metadata=metadata,
            materialized=materialized,
            mapping_hash=mapping_hash,
        )


def _manifest(value: Discovered) -> dict:
    limit: int | None = value.max_parallel
    if limit is not None and (type(limit) is not int or limit < 1):
        raise ArtifactError("max_parallel must be a positive integer")
    items: dict[str, dict] = {}
    for item in value.items:
        if not isinstance(item, Item) or not isinstance(item.id, str):
            raise ArtifactError("Expected Item with a string ID")
        key: str = component(item.id)
        if key in items:
            raise ArtifactError(f"Duplicate runtime item: {key}")
        if item.depends_on:
            raise ArtifactError("Runtime items cannot declare item dependencies")
        items[key] = dict(item.args)
    return {"items": items, "tags": value.tags, "max_parallel": limit}
