"""Compile a verified checkout in its frozen environment outside the control plane."""

import json
import os
import subprocess
import sys
from pathlib import Path
from uuid import UUID

from filelock import FileLock

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.models import Payload
from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.main._install_bundle import install_bundle
from dagnet.snapshots.models import Bundle


def compile_generation(
    *,
    store: BlobStore,
    location: UUID,
    snapshot: UUID,
    name: str,
    target: str,
    bundle: Bundle,
) -> dict:
    cache: Path = store.cache
    project: Path = install_bundle(
        source=store.fetch(
            prefix="bundles",
            payload=Payload(f"{bundle.code_hash}.tar.zst", bundle.size, bundle.code_hash),
        ),
        expected=bundle,
        store=cache / "snapshots",
        location=location,
        snapshot=snapshot,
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
            _ = _run(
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
    output: str = _run(
        command=[
            str(interpreter),
            "-I",
            "-B",
            "-c",
            "import sys; sys.path.append(sys.argv[1]); from dagnet.cli.main._compile_snapshot import compile_snapshot; compile_snapshot()",
            str(Path(__file__).resolve().parents[3]),
            name,
            target,
        ],
        project=project,
        env=env,
    )
    return json.loads(output)


def _run(*, command: list[str], project: Path, env: dict[str, str]) -> str:
    process: subprocess.CompletedProcess = subprocess.run(
        command, cwd=project, env=env, capture_output=True, text=True, check=False
    )
    if process.returncode:
        raise SnapshotError(
            process.stderr.strip()
            or f"Snapshot compilation exited {process.returncode}"
        )
    return process.stdout
