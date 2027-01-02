"""Run a mapped asset and publish the exact ordered item references."""

import hashlib
import json
from collections.abc import Callable, Mapping
from copy import copy
from dataclasses import replace
from functools import partial
from pathlib import Path
from tempfile import TemporaryDirectory
from uuid import UUID, uuid4

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.publish import publish as publish_file
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.engine.classes.input_reads import InputReads
from dagnet.engine.classes.result_history import ResultHistory
from dagnet.engine.main._reuse_result import reuse_result
from dagnet.python_nodes.models import Discovered
from dagnet.runtime.asset_io.constants import WINNERS


def _accept_index(
    *, history: ResultHistory, response: object, version: ArtifactVersion,
    identity: dict, reads: InputReads, key: str | None,
) -> ArtifactVersion:
    store: BlobStore = history.store
    if not isinstance(response, dict) or not isinstance(response.get("index"), str):
        raise ArtifactError("Missing runtime item results")
    staged: BlobStore = copy(store)
    staged.upload_owner = uuid4()
    with store.index.upload_lock(staged.upload_owner), TemporaryDirectory() as directory:
        index: Path = Path(directory) / "items.json"
        index.write_bytes(response["index"].encode())
        _ = publish_file(store=staged, version=version, path=index, codec=WINNERS)
        manifest: Manifest | None = staged.pending_manifest
        if manifest is None or (history.exchange is not None and manifest.digest != response["digest"]):
            raise ArtifactError("Runtime aggregate differs from accepted results")
        if history.exchange is not None:
            history.record(version=version, manifest=manifest, key=key if reads.reusable else None,
                           inputs=reads.requests, outcome={"status": "built", **identity}, reason="build")
        store.commit_manifest(manifest)
    return version


def run_items(
    *, history: ResultHistory, source: ArtifactVersion, version: ArtifactVersion,
    task: tuple[partial, Callable[..., object] | None], identity: dict, reads: InputReads,
    lookup: tuple[str | None, str | None, Mapping[str, ArtifactVersion], bool],
) -> ArtifactVersion:
    operation, function = task
    key, expected, inputs, pinned = lookup
    store: BlobStore = history.store
    batch: Discovered = reads.items(store=store, source=source)
    response: object = None
    if history.exchange is not None:
        prefix: str = version_prefix(source)
        response = history.exchange(name=version.asset, operation="expand_items", body={
            "version": prefix, "store_hash": history.store_hash,
            "content_digest": store.manifest(prefix).content_digest,
            "keys": [item.id for item in batch.items], "max_parallel": batch.max_parallel,
        })
    winners: list[tuple[str, str]] = []
    for item in batch.items:
        current: ArtifactVersion = _reserve(history=history, version=version, item_id=item.id)
        item_key: str | None = hashlib.sha256(f"{key}\n{item.id}".encode()).hexdigest() if key else None
        if item_key and expected and expected == identity["version_hash"] and version.asset in history.reuse:
            hit: tuple[ArtifactVersion, InputReads] | None = reuse_result(
                history=history, version=current, cache_key=item_key, graph=expected,
                inputs=inputs, pinned=pinned,
            )
            if hit is not None:
                previous: str = version_prefix(hit[0])
                winners.append((previous, store.manifest(previous).digest))
                reads.include(hit[1])
                continue
        observed: InputReads = InputReads()
        observed.requests[source.asset] = {**reads.requests[source.asset]}
        result: object = (
            operation(version=current, reads=observed)
            if function is None else
            operation(version=current, reads=observed, invocation=(function, dict(item.args)))
        )
        if result != current:
            raise ArtifactError(f"Missing result for {version.asset}[{item.id}]")
        path: str = version_prefix(current)
        history.record(version=current, key=item_key if observed.reusable else None, inputs=observed.requests,
                       outcome={"status": "built", **identity}, reason="build")
        winners.append((path, store.manifest(path).digest))
        reads.include(observed)
    if history.exchange is None:
        response = {"index": json.dumps(winners, separators=(",", ":"))}
    elif batch.items:
        response = history.exchange(name=version.asset, operation="item_index", body={"store_hash": history.store_hash})
    return _accept_index(history=history, response=response, version=version, identity=identity, reads=reads, key=key)


def _reserve(*, history: ResultHistory, version: ArtifactVersion, item_id: str) -> ArtifactVersion:
    current: ArtifactVersion = replace(version, item=item_id)
    if history.exchange is not None:
        owner: object = history.exchange(name=version.asset, operation="claim_item", body={
            "store_hash": history.store_hash, "item_key": item_id,
        })
        if not isinstance(owner, dict):
            raise ArtifactError("Missing item claim")
        current = replace(current, claim=UUID(owner["claim"]))
    return current
