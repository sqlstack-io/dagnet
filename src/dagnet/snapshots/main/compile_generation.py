"""Install an immutable location copy and compile it outside the control plane."""

import json
import os
import subprocess
from pathlib import Path
from uuid import UUID

from dagnet.snapshots.classes.bundle_store import BundleStore
from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.main.install_bundle import install_bundle
from dagnet.snapshots.main.prepare_environment import prepare_environment
from dagnet.snapshots.models import Bundle


def compile_generation(
    *, bundles: BundleStore, location: UUID, snapshot: UUID, name: str, bundle: Bundle
) -> dict:
    cache: Path = bundles.store.cache
    project: Path = install_bundle(
        source=bundles.fetch(bundle),
        expected=bundle,
        store=cache / "snapshots",
        location=location,
        snapshot=snapshot,
    )
    interpreter: Path = prepare_environment(project=project, cache=cache, bundle=bundle)
    process: subprocess.CompletedProcess = subprocess.run(
        [
            interpreter,
            "-B",
            "-c",
            "from dagnet.cli.main._compile_snapshot import compile_snapshot; compile_snapshot()",
            name,
        ],
        cwd=project,
        env={
            key: value
            for key, value in os.environ.items()
            if not key.startswith("DGN_")
        },
        capture_output=True,
        text=True,
        check=False,
    )
    if process.returncode:
        raise SnapshotError(
            process.stderr.strip()
            or f"Snapshot compilation exited {process.returncode}"
        )
    return json.loads(process.stdout)
