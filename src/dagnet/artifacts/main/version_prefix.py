"""Use the same unambiguous object keys on disk and in S3."""

import re

from dagnet.artifacts.constants import (
    ARTIFACTS,
    SNAPSHOT_KEY,
    TRANSIENT,
    UUID_VERSION,
)
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.component import component
from dagnet.artifacts.models import ArtifactVersion


def version_prefix(version: ArtifactVersion) -> str:
    if version.run_id.version != UUID_VERSION:
        raise ArtifactError("Artifact run IDs must be UUIDv7")
    if not re.fullmatch(r"keep|transient|[1-9][0-9]*d", version.retention):
        raise ArtifactError("Expected keep, transient or a duration such as 90d")
    parts: list[str] = [
        f"{SNAPSHOT_KEY}={component(version.snapshot)}",
        TRANSIENT if version.retention == TRANSIENT else ARTIFACTS,
        component(version.asset),
    ]
    keys: set[str] = {"v", "item", SNAPSHOT_KEY}
    for key, value in version.partition:
        if key in keys:
            raise ArtifactError(f"Duplicate or reserved partition key: {key}")
        keys.add(key)
        parts.append(f"{component(key)}={component(value)}")
    parts.append(f"v={version.run_id}")
    if version.item is not None:
        parts.append(f"item={component(version.item)}")
    if version.claim is not None:
        if version.item is None or version.claim.version != UUID_VERSION:
            raise ArtifactError("A claim requires an item and a UUIDv7 claim ID")
        parts.append(f"claim={version.claim}")
    return "/".join(parts)
