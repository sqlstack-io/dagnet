"""Create a frozen dependency environment once per verified lock file."""

import os
import subprocess
from pathlib import Path

import psutil
from filelock import FileLock

from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.models import Bundle


def prepare_environment(*, project: Path, cache: Path, bundle: Bundle) -> Path:
    environments: Path = cache / "envs"
    environments.mkdir(parents=True, exist_ok=True)
    environment: Path = environments / bundle.env_hash
    interpreter: Path = environment / (
        "Scripts/python.exe" if psutil.WINDOWS else "bin/python"
    )
    ready: Path = environment / ".ready"
    with FileLock(environment.with_suffix(".lock")):
        if ready.exists() and interpreter.is_file():
            return interpreter
        result: subprocess.CompletedProcess = subprocess.run(
            ["uv", "sync", "--frozen", "--no-install-project", "--no-dev"],
            cwd=project,
            env={
                **os.environ,
                "UV_PROJECT_ENVIRONMENT": str(environment),
                "UV_CACHE_DIR": str(cache / "wheels"),
            },
            check=False,
        )
        if result.returncode or not interpreter.is_file():
            raise SnapshotError(f"Could not build environment {bundle.env_hash}")
        ready.touch()
        return interpreter
