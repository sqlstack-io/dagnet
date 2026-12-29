"""Private messages between the run interpreter and one sized asset."""

from pathlib import Path

from pydantic import BaseModel

from dagnet.artifacts.models import ArtifactVersion


class NodeRequest(BaseModel, extra="forbid"):
    project: Path
    target: str
    version: ArtifactVersion
    inputs: dict[str, ArtifactVersion]
    pinned: bool
    vars: dict[str, object]
    config_fingerprint: str
    cpu: int
    memory: int
