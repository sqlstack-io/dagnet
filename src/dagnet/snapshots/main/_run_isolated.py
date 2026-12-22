"""Compile a verified checkout in its frozen environment outside the control plane."""

import subprocess
from pathlib import Path

from dagnet.snapshots.exceptions import SnapshotError


def run_isolated(*, command: list[str], project: Path, env: dict[str, str]) -> str:
    process: subprocess.CompletedProcess = subprocess.run(
        command, cwd=project, env=env, capture_output=True, text=True, check=False
    )
    if process.returncode:
        raise SnapshotError(
            process.stderr.strip()
            or f"Snapshot compilation exited {process.returncode}"
        )
    return process.stdout
