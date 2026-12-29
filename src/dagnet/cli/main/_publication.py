"""Submit a checkout over an authenticated connection and wait for its compile result."""

import json
import sys
import time
from dataclasses import asdict
from pathlib import Path
from tempfile import TemporaryDirectory
from uuid import UUID

from dagnet._native import PublicationClient
from dagnet.snapshots.constants import LAYOUT
from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.main.pack_bundle import pack_bundle
from dagnet.snapshots.main.read_checkout import read_checkout
from dagnet.snapshots.models import Bundle, Checkout, ProjectLayout


def publish_checkout(
    *,
    root: Path,
    typed: str | None,
    client: PublicationClient,
    no_browser: bool = False,
    pin_queued: bool = False,
    layout: ProjectLayout = LAYOUT,
) -> int:
    checkout: Checkout = read_checkout(root=root, typed=typed, layout=layout)
    print(f"Publishing snapshot {checkout.name}...", file=sys.stderr)
    with TemporaryDirectory() as scratch:
        archive: Path = Path(scratch) / "project.tar.zst"
        bundle: Bundle = pack_bundle(root=root, output=archive, layout=layout)
        source: dict = {
            **asdict(bundle),
            "branch": checkout.branch,
            "commit": checkout.commit,
            "dirty": bool(checkout.changed_files),
            **({"pin_queued": True} if pin_queued else {}),
        }
        client.prepare(
            checkout.name,
            (
                no_browser,
                json.dumps({"source": source, "changed_files": checkout.changed_files}),
            ),
        )
        path: list[str] = [checkout.name, "bundles", bundle.code_hash, str(bundle.size)]
        if json.loads(client.request(path)) is not True:
            if (
                json.loads(client.request(path, upload=archive.read_bytes()))
                is not True
            ):
                raise SnapshotError("The server did not verify the uploaded bundle")
    request: list[str] = [checkout.name, "requests"]
    identity: UUID = UUID(json.loads(client.request(request, json.dumps(source))))
    print("Waiting for the location to compile...", file=sys.stderr)
    while True:
        status: dict | None = json.loads(client.request([*request, str(identity)]))
        if status is None:
            raise SnapshotError("Publication no longer exists")
        if status["error"] is not None:
            raise SnapshotError(status["error"])
        generation: int | None = status["generation"]
        if generation is not None:
            print(f"Published snapshot {checkout.name}, generation {generation}.")
            return generation
        time.sleep(0.5)
