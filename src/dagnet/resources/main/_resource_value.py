"""Read a profile reference or the amounts in one override."""

from dagnet.resources.constants import (
    ASSIGN,
    CPU,
    DOT,
    EXTRA,
    GPU,
    GPU_MEMORY,
    MEMORY,
    SELECTOR,
)
from dagnet.resources.exceptions import ResourceError
from dagnet.resources.models import Resources


def resource_value(*, value: str, profiles: dict[str, Resources]) -> Resources:
    if ASSIGN not in value:
        if value not in profiles:
            raise ResourceError(f"Unknown resource profile: {value}")
        return profiles[value]
    amounts: dict[str, object] = {}
    selectors: dict[str, list[str]] = {}
    extra: dict[str, float] = {}
    for pair in value.split(","):
        key, _, raw = pair.partition("=")
        if not raw:
            raise ResourceError(f"Expected key=value in {pair!r}")
        if key == CPU:
            amounts[key] = int(raw)
        elif key == GPU:
            amounts[key] = float(raw)
        elif key in {MEMORY, GPU_MEMORY}:
            amounts[key] = raw
        elif key.startswith(f"{EXTRA}."):
            extra[key.partition(".")[2]] = float(raw)
        elif DOT in key:
            selectors[key] = [raw]
        else:
            raise ResourceError(f"Unknown resource: {key}")
    return Resources.model_validate({**amounts, SELECTOR: selectors, EXTRA: extra})
