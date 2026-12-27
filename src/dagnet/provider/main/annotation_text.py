"""Render a provider field type without reading the setting."""

from types import UnionType
from typing import Annotated, Literal, Union, get_args, get_origin


def annotation_text(annotation: object) -> str:
    """An annotation as a reader writes it: `SecretStr | None`, `list[str]` or `Literal['gzip']`."""

    if annotation is None or annotation is type(None):
        return "None"
    origin: object = get_origin(annotation)
    arguments: tuple[object, ...] = get_args(annotation)
    if origin is None or not arguments:
        if isinstance(annotation, type):
            return annotation.__name__
        return str(annotation).replace("typing.", "")
    if origin is Annotated:
        return annotation_text(arguments[0])
    if origin is Literal:
        return f"Literal[{', '.join(repr(argument) for argument in arguments)}]"
    parts: list[str] = [annotation_text(argument) for argument in arguments]
    if origin is Union or origin is UnionType:
        return " | ".join(parts)
    name: str = (
        origin.__name__
        if isinstance(origin, type)
        else str(origin).replace("typing.", "")
    )
    return f"{name}[{', '.join(parts)}]"
