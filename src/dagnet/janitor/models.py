"""Validated janitor policy and reviewable cleanup actions."""

from dataclasses import dataclass
from typing import Literal

from pydantic import BaseModel, PositiveInt, StrictBool

from dagnet.janitor.types import Action


class JanitorJob(BaseModel, extra="forbid"):
    target: str
    exclude_patterns: tuple[str, ...] = ()


class Policy(BaseModel, extra="forbid"):
    enabled: StrictBool = False
    delete_tracked_only: Literal[True] = True
    exclude_patterns: tuple[str, ...] = ()
    archive_days: PositiveInt = 7
    jobs: dict[str, JanitorJob] = {}


@dataclass(frozen=True)
class Candidate:
    prefix: str
    action: Action
    digest: str | None
    size: int | None
    owner: str | None
