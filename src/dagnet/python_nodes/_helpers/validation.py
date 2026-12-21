"""Validate audit declarations and fixed execution limits."""

import math
import re

from dagnet.python_nodes.exceptions import PythonNodeDiscoveryError


def validate_audit_case(
    *,
    name: str,
    definition: str,
    minimum_samples: int | None,
    evidence_limit: int | None,
    meta: dict[str, object] | None,
) -> None:
    if not re.fullmatch(r"[a-z_][a-z_0-9]*", name):
        raise PythonNodeDiscoveryError("AuditCase name must be a lowercase identifier")
    if not definition.strip():
        raise PythonNodeDiscoveryError("AuditCase definition must be non-empty")
    for key, value in (
        ("minimum_samples", minimum_samples),
        ("evidence_limit", evidence_limit),
    ):
        if value is not None and (type(value) is not int or value < 0):
            raise PythonNodeDiscoveryError(f"AuditCase {key} must be a non-negative integer")
    if meta is not None:
        if not isinstance(meta, dict):
            raise PythonNodeDiscoveryError(
                f"AuditCase '{name}' meta must be a mapping of JSON values, got {meta!r}"
            )
        _validate_meta(value=meta, path="meta", name=name, ancestors=set())


def _validate_meta(*, value: object, path: str, name: str, ancestors: set[int]) -> None:
    if value is None or isinstance(value, (str, int)):
        return
    if isinstance(value, float) and math.isfinite(value):
        return
    if id(value) in ancestors:
        raise PythonNodeDiscoveryError(f"AuditCase '{name}' meta contains a cycle at {path}")
    if isinstance(value, dict):
        for key, item in value.items():
            if not isinstance(key, str):
                raise PythonNodeDiscoveryError(
                    f"AuditCase '{name}' meta must map string keys to JSON values; key {key!r} in {path} is not a string"
                )
            _validate_meta(
                value=item, path=f"{path}[{key!r}]", name=name, ancestors=ancestors | {id(value)}
            )
    elif isinstance(value, (list, tuple)):
        for index, item in enumerate(value):
            _validate_meta(
                value=item, path=f"{path}[{index}]", name=name, ancestors=ancestors | {id(value)}
            )
    else:
        raise PythonNodeDiscoveryError(
            f"AuditCase '{name}' meta must map string keys to JSON values; {path} is not JSON-serialisable: {value!r}"
        )


def execution_limit_seconds(text: str) -> int | None:
    match: re.Match[str] | None = re.fullmatch(
        r"(?:([0-9]+)d)?(?:([0-9]+)h)?(?:([0-9]+)m)?(?:([0-9]+)s)?", text.strip()
    )
    if match is None:
        return None
    seconds: int = sum(int(n) * scale for n, scale in zip(match.groups("0"), (86400, 3600, 60, 1)))
    return seconds if 0 < seconds < 2**64 else None
