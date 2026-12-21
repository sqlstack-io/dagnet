"""Read Git metadata on the publishing machine only."""

import subprocess
from pathlib import Path

from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.main._snapshot_name import snapshot_name
from dagnet.snapshots.models import Checkout


def read_checkout(*, root: Path, typed: str | None) -> Checkout:
    if not any((path / ".git").exists() for path in (root, *root.parents)):
        return Checkout(snapshot_name(typed=typed, branch=None), None, None, ())
    branch: str | None = (
        _git(root=root, args=["branch", "--show-current"]).strip() or None
    )
    commit: str | None = (
        _git(
            root=root, args=["rev-parse", "--verify", "--quiet", "HEAD"], unborn=True
        ).strip()
        or None
    )
    changes: str = _git(
        root=root,
        args=[
            "status",
            "--porcelain=v1",
            "--no-renames",
            "-z",
            "--untracked-files=all",
            "--",
            ".",
        ],
    )
    return Checkout(
        snapshot_name(typed=typed, branch=branch),
        branch,
        commit,
        tuple(entry[3:] for entry in changes.split("\0") if entry),
    )


def _git(*, root: Path, args: list[str], unborn: bool = False) -> str:
    result: subprocess.CompletedProcess = subprocess.run(
        ["git", *args], cwd=root, capture_output=True, check=False, text=True
    )
    if result.returncode and not (unborn and result.returncode == 1):
        raise SnapshotError(f"Could not inspect checkout: {result.stderr.strip()}")
    return result.stdout
