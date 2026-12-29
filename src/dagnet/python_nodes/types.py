"""Public Python-node authoring type declarations."""

from enum import StrEnum
from typing import Annotated, NotRequired, TypedDict

from pydantic import Field, StringConstraints

type ResourceSize = Annotated[
    str, StringConstraints(pattern=r"^[1-9][0-9]*(Ki|Mi|Gi)$")
]
type ResourceName = Annotated[
    str, StringConstraints(pattern=r"^[a-zA-Z_][a-zA-Z_0-9-]*$")
]
type ResourceAmount = Annotated[float, Field(strict=True, gt=0, allow_inf_nan=False)]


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
