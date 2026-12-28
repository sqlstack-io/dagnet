"""Preserve TOML types and never stringify arbitrary provider objects or secrets."""

from datetime import date, datetime, time

from dagnet.artifacts.exceptions import ArtifactError


def typed_settings(value: object) -> object:
    if value is None or type(value) in (str, bool, int):
        return value
    if type(value) is float:
        return ("float", value.hex())
    if type(value) in (date, datetime, time):
        return (type(value).__name__, value.isoformat())
    if type(value) is list:
        return ("list", [typed_settings(item) for item in value])
    if type(value) is dict and all(type(key) is str for key in value):
        return ("dict", [(key, typed_settings(item)) for key, item in value.items()])
    raise ArtifactError("Unsupported setting for result reuse")
