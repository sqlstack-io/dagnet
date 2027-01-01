"""Private messages between the run interpreter and one sized asset."""

from pathlib import Path
from types import MappingProxyType
from uuid import UUID, uuid4

from pydantic import BaseModel, Field, StrictBool

from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.resources.models import LeasedResources


class NodePublication(BaseModel, extra="forbid"):
    manifest: Manifest
    reusable: StrictBool
    requests: dict[str, dict]


class NodeRequest(BaseModel, extra="forbid"):
    owner: UUID = Field(default_factory=uuid4)
    project: Path
    target: str
    run_id: str
    job_retry: tuple[int, int] | None = None
    version: ArtifactVersion
    inputs: dict[str, ArtifactVersion]
    pinned: bool
    vars: dict[str, object]
    config_fingerprint: str
    cpu: int
    memory: int
    gpu: float
    gpu_memory: int
    extra: dict[str, float]

    @property
    def resources(self) -> LeasedResources:
        return LeasedResources(
            cpu=self.cpu,
            memory=self.memory,
            gpu=self.gpu,
            gpu_memory=self.gpu_memory,
            extra=MappingProxyType(self.extra),
        )
