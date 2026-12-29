"""Validate every profile, including profiles outside the current selection."""

from pydantic import TypeAdapter

from dagnet.python_nodes.models import Resources
from dagnet.resources.types import ResourceName


def read_resource_profiles(profiles: object) -> dict[str, Resources]:
    return TypeAdapter(dict[ResourceName, Resources]).validate_python(
        {} if profiles is None else profiles
    )
