"""Compile a verified checkout in its frozen environment outside the control plane."""

import os
import sys
from pathlib import Path
from uuid import UUID

from filelock import FileLock

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.models import Payload
from dagnet.snapshots.constants import LAYOUT
from dagnet.snapshots.main._run_isolated import run_isolated
from dagnet.snapshots.main.install_bundle import install_bundle
from dagnet.snapshots.models import Bundle, ProjectLayout


def prepare_generation(
    *,
    store: BlobStore,
    location: UUID,
    snapshot: UUID,
    bundle: Bundle,
    layout: ProjectLayout = LAYOUT,
) -> tuple[Path, Path, dict[str, str]]:
    cache: Path = store.cache
    project: Path = install_bundle(
        source=store.fetch(
            prefix="bundles",
            payload=Payload(
                f"{bundle.code_hash}.tar.zst", bundle.size, bundle.code_hash
            ),
        ),
        expected=bundle,
        store=cache / "snapshots",
        location=location,
        snapshot=snapshot,
        layout=layout,
    )
    env: dict[str, str] = {
        key: os.environ[key]
        for key in ("PATH", "SYSTEMROOT", "TEMP", "TMPDIR")
        if key in os.environ
    }
    environment: Path = cache / "envs" / bundle.env_hash
    environment.parent.mkdir(parents=True, exist_ok=True)
    interpreter: Path = environment / (
        "Scripts/python.exe" if sys.platform.startswith("win") else "bin/python"
    )
    ready: Path = environment / ".ready"
    with FileLock(environment.with_suffix(".lock")):
        if not ready.exists() or not interpreter.is_file():
            _ = run_isolated(
                command=[
                    "uv",
                    "sync",
                    "--frozen",
                    "--no-install-project",
                    "--no-dev",
                    "--python",
                    sys.executable,
                ],
                project=project,
                env={
                    **env,
                    "UV_PROJECT_ENVIRONMENT": str(environment),
                    "UV_CACHE_DIR": str(cache / "wheels"),
                },
            )
            ready.touch()
        (environment / ".used").touch()
    return project, interpreter, env
