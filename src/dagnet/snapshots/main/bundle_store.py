"""Publish a checkout or compile the server's pending uploads at a location."""

from pathlib import Path

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.snapshots.models import Bundle


def bundle_store(*, source: dict, cache: Path) -> tuple[BlobStore, Bundle]:
    bundle: Bundle = Bundle(source["code_hash"], source["env_hash"], source["size"])
    uri: str = source["uri"].removesuffix(f"/bundles/{bundle.code_hash}.tar.zst")
    store: BlobStore = BlobStore(uri=uri, cache=cache, database=cache / "control.db")
    return store, bundle
