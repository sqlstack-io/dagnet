"""Use the same unambiguous object keys on disk and in S3."""

import re

from dagnet.artifacts.constants import RESERVED
from dagnet.artifacts.exceptions import ArtifactError


def component(value: str) -> str:
    if (
        not re.fullmatch(r"[a-zA-Z0-9_-][a-zA-Z0-9_.-]*", value)
        or value.endswith(".")
        or value in RESERVED
    ):
        raise ArtifactError(f"Invalid artifact path component: {value!r}")
    return value
