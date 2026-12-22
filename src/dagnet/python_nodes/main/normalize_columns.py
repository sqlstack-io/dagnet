"""Column declaration normalization for dataset-like Python nodes."""

from collections.abc import Sequence

from dagnet.python_nodes.models import SourceColumnEntry
from dagnet.python_nodes.types import PythonNodeColumnSpec


def normalize_columns(
    *,
    column_class: type[SourceColumnEntry],
    columns: Sequence[PythonNodeColumnSpec | SourceColumnEntry],
) -> tuple[SourceColumnEntry, ...]:
    normalized: list[SourceColumnEntry] = []
    column: PythonNodeColumnSpec | SourceColumnEntry
    for column in columns:
        if isinstance(column, column_class):
            normalized.append(column)
            continue
        column_type: object = column.get("type")
        nullable: object = column.get("nullable")
        description: object = column.get("description")
        meta: object = column.get("meta", {})
        normalized.append(
            column_class(
                name=str(column["name"]),
                type=str(column_type) if column_type is not None else None,
                nullable=bool(nullable) if nullable is not None else None,
                description=str(description) if description is not None else None,
                meta=meta if isinstance(meta, dict) else {},
            )
        )
    return tuple(normalized)
