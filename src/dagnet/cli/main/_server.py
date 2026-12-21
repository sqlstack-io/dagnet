"""Read grants and storage from the server's configuration, never the checkout."""

import json
import os
import tomllib
from pathlib import Path

from dagnet._native import serve
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.cli.models import ServerConfig
from dagnet.snapshots.classes.bundle_store import BundleStore
from dagnet.snapshots.exceptions import SnapshotError


def start_server(*, config: str) -> int:
    settings: ServerConfig = ServerConfig.model_validate(
        tomllib.loads(Path(config).read_text())
    )
    targets: list = []
    for name, target in settings.targets.items():
        if not name.replace("-", "_").isidentifier() or not name.isascii():
            raise SnapshotError(f"Invalid target name: {name}")
        grants: dict[str, str] = {}
        for role, variable in (
            ("location", target.location_token_env),
            ("session", target.session_env),
            ("deploy", target.deploy_key_env),
        ):
            if variable is None:
                continue
            token: str = os.environ.get(variable, "")
            if not token or token in grants:
                raise SnapshotError(
                    f"Set a distinct credential in {variable} for {name}"
                )
            grants[token] = role
        bundles: BundleStore = BundleStore(
            open_artifact_store(project=Path(config), target=name)
        )
        scope: dict = {
            "target": name,
            "location_id": str(target.location_id),
            "allow_named_snapshots": target.allow_named_snapshots,
        }
        targets.append((json.dumps(scope), json.dumps(grants), bundles))
    serve(
        (settings.listen, settings.database, _ready),
        ("{}", settings.snapshot_retention_days),
        targets,
    )

    return 0


def _ready(address: str) -> None:
    print(f"Listening on {address}", flush=True)
