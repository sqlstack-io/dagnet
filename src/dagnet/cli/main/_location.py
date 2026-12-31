"""Publish a checkout or compile the server's pending uploads at a location."""

import json
import os
import sys
import time
from pathlib import Path
from types import SimpleNamespace
from uuid import UUID, uuid4

from dagnet._native import PublicationClient
from dagnet.cli.constants import LOCATION_WORKER, LOCATION_TOKEN_ENV
from dagnet.cli.main._publication import publish_checkout
from dagnet.cli.main._evaluate_pinned import evaluate_pinned
from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.main.bundle_store import bundle_store
from dagnet.snapshots.main.compile_generation import compile_generation


def publication_command(args: SimpleNamespace) -> int:
    token: str | None = None
    if args.command == LOCATION_WORKER:
        token = os.environ.get(LOCATION_TOKEN_ENV)
        if not token or not token.strip():
            raise SnapshotError(f"Set {LOCATION_TOKEN_ENV} for the location")
    client: PublicationClient = PublicationClient.for_target(
        args.location_server_url,
        token,
        (args.location_id, args.target),
        args.allow_http_login,
    )
    if token is None:
        _ = publish_checkout(
            root=Path(getattr(args, "project_dir", ".")).resolve(),
            typed=getattr(args, "snapshot", None),
            client=client,
            no_browser=args.login_no_browser,
            pin_queued=getattr(args, "pin_queued", False),
        )
        return 0
    location: UUID = UUID(args.location_id)
    if json.loads(client.request(["uploads"])) is not True:
        raise SnapshotError(
            f"Target {args.target} does not accept uploads. Set artifact_store under [targets.{args.target}] in server.toml."
        )
    print(
        f"Serving location {location} for {args.target}: uploaded checkouts (artifact_store configured).",
        file=sys.stderr,
    )
    cache: Path = Path.home() / ".dagnet" / "locations" / str(location)
    cache.mkdir(parents=True, exist_ok=True)
    session: str = str(uuid4())
    while True:
        pending: dict | None = json.loads(client.request(["pending"]))
        if pending is None:
            work: dict | None = json.loads(
                client.request(["work"], json.dumps(session))
            )
            if work is None:
                time.sleep(1)
                continue
            outcome: dict = evaluate_pinned(work=work, cache=cache)
            client.request(
                ["work", work["evaluation"]["evaluation_id"]],
                json.dumps(
                    {
                        "session_id": session,
                        "claim_id": work["claim_id"],
                        "outcome": outcome,
                    }
                ),
            )
            continue
        result: dict = _compile(
            pending=pending, location=location, cache=cache, target=args.target
        )
        client.request(
            [pending["name"], "requests", pending["snapshot_id"]], json.dumps(result)
        )


def _compile(*, pending: dict, location: UUID, cache: Path, target: str) -> dict:
    source: dict = pending["source"]
    try:
        store, bundle = bundle_store(source=source, cache=cache)
        return {
            "Ok": compile_generation(
                store=store,
                location=location,
                snapshot=UUID(pending["snapshot_id"]),
                name=pending["name"],
                target=target,
                bundle=bundle,
            )
        }
    except (OSError, ValueError) as error:
        return {"Err": str(error)}
