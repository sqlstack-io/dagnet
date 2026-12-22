"""Serialize one task's return value without pickling user objects."""

import json
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import Any

from dagnet.artifacts.classes.artifact_dir import ArtifactDir
from dagnet.artifacts.classes.artifact_file import ArtifactFile
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.main.publish import publish
from dagnet.artifacts.models import ArtifactVersion
from dagnet.runtime.asset_io.constants import ARROW, HANDLE, JSON, PANDAS, POLARS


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
            path = Path(scratch) / "value.json"
            path.write_text(json.dumps(value, allow_nan=False), encoding="utf-8")
        return publish(
            store=store,
            version=version,
            path=path,
            codec=codec,
            metadata=metadata,
            materialized=materialized,
        )
