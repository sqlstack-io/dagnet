"""Read Git metadata on the publishing machine only."""

import subprocess
from pathlib import Path

from dagnet.snapshots.constants import LAYOUT
from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.main._project_files import project_files
from dagnet.snapshots.main._snapshot_name import snapshot_name
from dagnet.snapshots.models import Checkout, ProjectLayout


def read_checkout(
    *, root: Path, typed: str | None, layout: ProjectLayout = LAYOUT
) -> Checkout:
    root = root.resolve()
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
    project_prefix: str = _git(
        root=root, args=["rev-parse", "--show-prefix"]
    ).removesuffix("\n")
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
    paths: set[Path] = {
        Path(entry[3:].removeprefix(project_prefix))
        for entry in changes.split("\0")
        if entry and not entry.endswith("/")
    }
    return Checkout(
        snapshot_name(typed=typed, branch=branch),
        branch,
        commit,
        tuple(
            path.as_posix()
            for path in project_files(root=root, layout=layout, changes=paths)
        ),
    )


def _git(*, root: Path, args: list[str], unborn: bool = False) -> str:
    result: subprocess.CompletedProcess = subprocess.run(
        ["git", *args], cwd=root, capture_output=True, check=False
    )
    if result.returncode and not (unborn and result.returncode == 1):
        raise SnapshotError(f"Could not inspect checkout: {result.stderr.decode().strip()}")
    return result.stdout.decode()
