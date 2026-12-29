"""Private messages between the run interpreter and one sized asset."""

from pathlib import Path
from uuid import UUID, uuid4

from pydantic import BaseModel, Field

from dagnet.artifacts.models import ArtifactVersion


class NodeRequest(BaseModel, extra="forbid"):
    owner: UUID = Field(default_factory=uuid4)
    project: Path
    target: str
    version: ArtifactVersion
    inputs: dict[str, ArtifactVersion]
    pinned: bool
    vars: dict[str, object]
    config_fingerprint: str
    cpu: int
    memory: int
