"""Only an explicit name can select the scheduled snapshot."""

import re

from dagnet.snapshots.constants import DEFAULT
from dagnet.snapshots.exceptions import SnapshotError


def snapshot_name(*, typed: str | None, branch: str | None) -> str:
    source: str | None = typed if typed is not None else branch
    if source is None:
        raise SnapshotError("Specify --snapshot outside a Git branch")
    name: str = re.sub("[^a-z0-9]+", "_", source.lower()).strip("_")
    if not name:
        raise SnapshotError("Specify a snake_case name such as --snapshot experiment")
    if typed is not None and typed != name:
        raise SnapshotError(f"Snapshot names use snake_case. Try --snapshot {name}")
    if typed is None and name == DEFAULT:
        raise SnapshotError(
            "Publishing the scheduled snapshot requires --snapshot default"
        )
    return name
