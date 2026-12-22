"""Publish a checkout or compile the server's pending uploads at a location."""

import json
import os
import sys
import time
from pathlib import Path
from types import SimpleNamespace
from uuid import UUID

from dagnet._native import PublicationClient
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.cli.constants import LOCATION
from dagnet.cli.main._publication import publish_checkout
from dagnet.snapshots.classes.bundle_store import BundleStore
from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.main.compile_generation import compile_generation
from dagnet.snapshots.models import Bundle


def publication_command(args: SimpleNamespace) -> int:
    location: UUID = UUID(args.location_id)
    token: str | None = None
    if args.command == LOCATION:
        token = os.environ.get("DAGNET_LOCATION_TOKEN")
        if not token or not token.strip():
            raise SnapshotError("Set DAGNET_LOCATION_TOKEN for the location")
    client: PublicationClient = PublicationClient(
        args.location_server_url, token, str(location), args.target
    )
    if token is None:
        _ = publish_checkout(
            root=Path(getattr(args, "project_dir", ".")).resolve(),
            typed=getattr(args, "snapshot", None),
            client=client,
        )
        return 0
    print(f"Serving location {location} for {args.target}...", file=sys.stderr)
    cache: Path = Path.home() / ".dagnet" / "locations" / str(location)
    cache.mkdir(parents=True, exist_ok=True)
    while True:
        pending: dict | None = json.loads(client.request(["pending"]))
        if pending is None:
            time.sleep(1)
            continue
        result: dict = _compile(
            pending=pending, location=location, cache=cache, target=args.target
        )
        client.request(
            [pending["name"], "requests", pending["snapshot_id"]], json.dumps(result)
        )


def _compile(*, pending: dict, location: UUID, cache: Path, target: str) -> dict:
    source: dict = pending["source"]
    bundle: Bundle = Bundle(source["code_hash"], source["env_hash"], source["size"])
    uri: str = source["uri"].removesuffix(f"/bundles/{bundle.code_hash}.tar.zst")
    try:
        store: BlobStore = BlobStore(
            uri=uri, cache=cache, database=cache / "control.db"
        )
        return {
            "Ok": compile_generation(
                bundles=BundleStore(store),
                location=location,
                snapshot=UUID(pending["snapshot_id"]),
                name=pending["name"],
                target=target,
                bundle=bundle,
            )
        }
    except (OSError, ValueError) as error:
        return {"Err": str(error)}
