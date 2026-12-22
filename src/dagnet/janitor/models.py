"""Validated janitor policy and reviewable cleanup actions."""

from dataclasses import dataclass
from typing import Literal

from pydantic import BaseModel, NonNegativeInt, StrictBool

from dagnet.janitor.types import Action


class Policy(BaseModel, extra="forbid"):
    enabled: StrictBool = False
    delete_tracked_only: Literal[True] = True
    exclude_patterns: tuple[str, ...] = ()
    retention_days: NonNegativeInt = 0
    archive_retention_days: NonNegativeInt = 7


@dataclass(frozen=True)
class Candidate:
    prefix: str
    action: Action
    digest: str | None
    size: int | None
    owner: str | None
