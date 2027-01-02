"""Restore a committed upstream result, keeping file handles lazy."""

import json

from dagnet.artifacts.classes.artifact_file import ArtifactFile
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.resolve import resolve
from dagnet.artifacts.models import ArtifactVersion
from dagnet.python_nodes.models import Discovered, Item
from dagnet.runtime.asset_io.constants import ARROW, HANDLE, ITEMS, JSON, PANDAS, POLARS


def load_input(*, store: BlobStore, version: ArtifactVersion) -> object:
    codec, handle = resolve(store=store, version=version)
    if codec == HANDLE:
        return handle
    if not isinstance(handle, ArtifactFile):
        raise ArtifactError(f"Expected one file for codec {codec}")
    if codec in (JSON, ITEMS):
        with handle.open() as stream:
            data: dict = json.load(stream)
        if codec == JSON:
            return data
        return Discovered(
            items=tuple(Item(id=key, args=args) for key, args in data["items"].items()),
            tags=data["tags"],
            max_parallel=data["max_parallel"],
        )
    if codec == POLARS:
        import polars

        return polars.read_parquet(handle.download())
    if codec == PANDAS:
        import pandas

        return pandas.read_parquet(handle.download())
    if codec == ARROW:
        import pyarrow.parquet as pq

        return pq.ParquetFile(handle.download()).read()
    raise ArtifactError(f"Unknown artifact codec: {codec}")
