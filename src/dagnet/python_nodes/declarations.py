"""Metadata consumed by Python decorators, independent of a host's catalog records."""

import json
import re
from dataclasses import dataclass, field
from enum import StrEnum
from typing import Protocol


class PythonNodeDiscoveryError(ValueError):
    """A declaration cannot be resolved into executable nodes."""


@dataclass(frozen=True)
class SourceColumnEntry:
    name: str
    type: str | None = None
    nullable: bool | None = None
    description: str | None = None
    meta: dict[str, object] = field(default_factory=dict)


class SourceWriteStrategy(StrEnum):
    APPEND = "append"
    DELETE_INSERT = "delete_insert"
    MERGE = "merge"
    TABLE = "table"


class MeasurementThresholds(Protocol):
    @property
    def warn(self) -> object | None: ...

    @property
    def error(self) -> object | None: ...


def validate_audit_case(
    *,
    name: str,
    definition: str,
    minimum_samples: int | None,
    evidence_limit: int | None,
    meta: dict[str, object] | None,
) -> None:
    if not re.fullmatch(r"[a-z_][a-z_0-9]*", name):
        raise ValueError("AuditCase name must be a lowercase identifier")
    if not definition.strip():
        raise ValueError("AuditCase definition must be non-empty")
    for key, value in (("minimum_samples", minimum_samples), ("evidence_limit", evidence_limit)):
        if value is not None and (type(value) is not int or value < 0):
            raise ValueError(f"AuditCase {key} must be a non-negative integer")
    if meta is not None:
        if not isinstance(meta, dict):
            raise ValueError("AuditCase meta must be a JSON object")
        json.dumps(meta, allow_nan=False)


def execution_limit_seconds(text: str) -> int | None:
    match = re.fullmatch(r"(?:([0-9]+)d)?(?:([0-9]+)h)?(?:([0-9]+)m)?(?:([0-9]+)s)?", text.strip())
    if match is None:
        return None
    seconds = sum(int(n) * scale for n, scale in zip(match.groups("0"), (86400, 3600, 60, 1)))
    return seconds if 0 < seconds < 2**64 else None
