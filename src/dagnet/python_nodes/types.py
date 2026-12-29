"""Public Python-node authoring type declarations."""

from enum import StrEnum
from typing import TYPE_CHECKING, NotRequired, TypedDict

if TYPE_CHECKING:
    from dagnet.resources.models import Resources

type AssetResources = Resources | str


class SkipMode(StrEnum):
    """Python-node skip propagation mode."""

    SOFT = "soft"
    HARD = "hard"


class PythonNodeColumnSpec(TypedDict):
    """Column declaration accepted by dataset-like Python node decorators."""

    name: str
    type: NotRequired[str]
    nullable: NotRequired[bool]
    description: NotRequired[str]
    meta: NotRequired[dict[str, object]]


class ColumnLineageRefSpec(TypedDict):
    """Graph-based upstream column reference accepted by Python node decorators."""

    node: str
    column: str


class PythonCheckSeverity(StrEnum):
    """Severity for Python check results."""

    ERROR = "error"
    WARN = "warn"


class NodeSetKind(StrEnum):
    """What a set dependency names: a job's selection or every node carrying a tag."""

    JOB = "job"
    TAG = "tag"
