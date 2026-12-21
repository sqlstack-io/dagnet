"""Publish from the checkout. Only a separately authenticated location compiles it."""

import json
import os
import sys
import tarfile
import time
from dataclasses import asdict
from pathlib import Path
from tempfile import TemporaryDirectory
from uuid import UUID

import zstandard

from dagnet._native import PublicationClient
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.cli.constants import LOCATION
from dagnet.snapshots.classes.bundle_store import BundleStore
from dagnet.snapshots.constants import DEFAULT
from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.main.compile_generation import compile_generation
from dagnet.snapshots.main.pack_bundle import pack_bundle
from dagnet.snapshots.main.read_checkout import read_checkout
from dagnet.snapshots.main.snapshot_name import snapshot_name
from dagnet.snapshots.models import Bundle, Checkout


def publication(
    *, command: str, target: str | None, project: str, snapshot: str | None = None
) -> int:
    target = target or os.environ.get("DGN_TARGET", "")
    origin: str = os.environ.get("DGN_SERVER_URL", "")
    if not target or not origin or not os.environ.get("DGN_LOCATION_ID"):
        raise SnapshotError("Specify the server, location and target")
    location: UUID = UUID(os.environ["DGN_LOCATION_ID"])
    if command == LOCATION:
        token: str = os.environ.pop("DGN_LOCATION_TOKEN", "")
        if not token:
            raise SnapshotError("Set DGN_LOCATION_TOKEN for this location")
        client: PublicationClient = PublicationClient(
            origin, token, str(location), target
        )
        bundles: BundleStore = BundleStore(
            open_artifact_store(project=Path(project), target=target)
        )
        print(f"Listening for snapshots on {target}...", file=sys.stderr)
        while True:
            _compile_next(client=client, bundles=bundles, location=location)
    root: Path = Path(project).resolve().parent
    checkout: Checkout = read_checkout(root=root, typed=snapshot)
    print(f"Publishing snapshot {checkout.name} to {target}...", file=sys.stderr)
    token = os.environ.get(
        "DGN_DEPLOY_KEY" if checkout.name == DEFAULT else "DGN_SESSION", ""
    )
    if not token:
        raise SnapshotError(
            "Confirm publication or supply a deploy key"
            if checkout.name == DEFAULT
            else "Sign in before publishing"
        )
    client = PublicationClient(origin, token, str(location), target)
    generation: int = _publish(root=root, checkout=checkout, client=client)
    print(f"Published snapshot {checkout.name}, generation {generation}.")
    return 0


def _publish(*, root: Path, checkout: Checkout, client: PublicationClient) -> int:
    with TemporaryDirectory() as scratch:
        archive: Path = Path(scratch) / "project.tar.zst"
        bundle: Bundle = pack_bundle(root=root, output=archive)
        path: list[str] = [checkout.name, "bundles", bundle.code_hash, str(bundle.size)]
        if not json.loads(client.request(path)):
            client.request(path, upload=archive.read_bytes())
    source: dict = {
        **asdict(bundle),
        "branch": checkout.branch,
        "commit": checkout.commit,
        "dirty": bool(checkout.changed_files),
    }
    request: list[str] = [checkout.name, "requests"]
    identity: str = json.loads(client.request(request, json.dumps(source)))
    print("Waiting for the location to compile...", file=sys.stderr)
    while True:
        status: dict | None = json.loads(client.request([*request, identity]))
        if status is None:
            raise SnapshotError("Publication no longer exists")
        if status["error"] is not None:
            raise SnapshotError(status["error"])
        if status["generation"] is not None:
            return status["generation"]
        time.sleep(0.5)


def _compile_next(
    *, client: PublicationClient, bundles: BundleStore, location: UUID
) -> None:
    work: dict | None = json.loads(client.request(["pending"]))
    if not work:
        time.sleep(1)
        return
    name: str = snapshot_name(typed=work["name"], branch=None)
    source: dict = json.loads(work["source"])
    bundle: Bundle = Bundle(source["code_hash"], source["env_hash"], source["size"])
    try:
        if not bundles.check(bundle=bundle, etag=source["etag"]):
            raise SnapshotError(
                "Snapshot bundle is no longer available. Retry publication."
            )
        plan: dict = compile_generation(
            bundles=bundles,
            location=location,
            snapshot=UUID(work["snapshot_id"]),
            name=name,
            bundle=bundle,
        )
        outcome: dict = {"Ok": plan}
    except (OSError, ValueError, tarfile.TarError, zstandard.ZstdError) as error:
        outcome = {"Err": str(error)}
    client.request([name, "requests", work["snapshot_id"]], json.dumps(outcome))
