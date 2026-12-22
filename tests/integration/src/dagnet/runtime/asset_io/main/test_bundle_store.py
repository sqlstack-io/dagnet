"""Both storage backends support upload reuse and zero-body integrity checks."""

import hashlib
from pathlib import Path

import obstore
import pytest

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.snapshots.classes.bundle_store import BundleStore
from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.models import Bundle
from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


@pytest.mark.parametrize(
    "test_case",
    [PayloadCase("equal length replacement", 6)],
    ids=lambda case: case.description,
)
def test_given_an_uploaded_bundle_when_republished_then_skip_transfer_and_detect_replacement(
    tmp_path: Path, uri: str, test_case: PayloadCase
) -> None:
    store: BlobStore = BlobStore(
        uri=uri, cache=tmp_path / "cache", database=tmp_path / "index"
    )
    bundles: BundleStore = BundleStore(store)
    source: Path = tmp_path / "archive"
    source.write_bytes(b"orders")
    bundle: Bundle = Bundle(
        hashlib.sha256(b"orders").hexdigest(), "", test_case.expected_size
    )
    assert bundles.check(bundle=bundle) is None
    etag: str = bundles.put(bundle=bundle, source=source)
    source.unlink()
    assert bundles.put(bundle=bundle, source=source) == etag
    assert bundles.fetch(bundle).read_bytes() == b"orders"
    key: str = f"bundles/{bundle.code_hash}.tar.zst"
    obstore.put(store.backend, key, b"edited")
    with pytest.raises(SnapshotError, match="integrity"):
        bundles.check(bundle=bundle, etag=etag)
    obstore.delete(store.backend, key)
    assert bundles.check(bundle=bundle, etag=etag) is None
