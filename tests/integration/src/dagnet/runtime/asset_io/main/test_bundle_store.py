"""Locations verify bundles from either store before caching them."""

import hashlib
from pathlib import Path

import obstore
import pytest

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.models import Payload
from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


@pytest.mark.parametrize(
    "test_case",
    [PayloadCase("equal length replacement", 6)],
    ids=lambda case: case.description,
)
def test_given_a_bundle_when_fetching_then_reject_replacement_and_repair_cache(
    tmp_path: Path, uri: str, test_case: PayloadCase
) -> None:
    store: BlobStore = BlobStore(
        uri=uri, cache=tmp_path / "cache", database=tmp_path / "index"
    )
    digest: str = hashlib.sha256(b"orders").hexdigest()
    payload: Payload = Payload(f"{digest}.tar.zst", test_case.expected_size, digest)
    key: str = f"bundles/{payload.name}"
    obstore.put(store.backend, key, b"edited")
    with pytest.raises(ArtifactError, match="Corrupt artifact"):
        store.fetch(prefix="bundles", payload=payload)
    obstore.put(store.backend, key, b"orders")
    cached: Path = store.fetch(prefix="bundles", payload=payload)
    cached.write_bytes(b"edited")
    assert store.fetch(prefix="bundles", payload=payload).read_bytes() == b"orders"
    obstore.delete(store.backend, key)
    assert store.fetch(prefix="bundles", payload=payload).read_bytes() == b"orders"
