from uuid import UUID

from pydantic import BaseModel, ConfigDict, Field, StrictBool


class ServerTarget(BaseModel):
    model_config: ConfigDict = ConfigDict(extra="forbid")
    location_id: UUID
    artifact_store: str
    allow_named_snapshots: StrictBool = False
    location_token_env: str
    session_env: str | None = None
    deploy_key_env: str | None = None


class ServerConfig(BaseModel):
    model_config: ConfigDict = ConfigDict(extra="forbid")
    listen: str = "127.0.0.1:8080"
    database: str
    snapshot_retention_days: int = Field(default=30, strict=True, gt=0, le=4294967295)
    targets: dict[str, ServerTarget] = Field(min_length=1)
