"""Discover decorated callbacks without executing them at publication time."""

import hashlib
from collections.abc import Iterator
from dataclasses import asdict
from pathlib import Path

from dagnet.cli._helpers.discovery import project_modules
from dagnet.orchestration_declarations.models.authoring import Sensor
from dagnet.snapshots.exceptions import SnapshotError


def sensors(*, root: Path, target: str, targets: set[str]) -> Iterator[Sensor]:
    seen: set[str] = set()
    for module in project_modules(root=root, folder="orchestration"):
        for value in vars(module).values():
            if not isinstance(value, Sensor):
                continue
            if value.function is None or not value.name:
                raise SnapshotError("A sensor must decorate a named function")
            if value.function.__module__ != module.__name__:
                continue
            if value.name in seen:
                raise SnapshotError(f"Duplicate sensor: {value.name}")
            seen.add(value.name)
            if set(value.targets) - targets:
                raise SnapshotError(f"Unknown target for sensor {value.name}")
            if not value.targets or target in value.targets:
                yield value


def sensor_definitions(*, root: Path, target: str, targets: set[str]) -> dict:
    result: dict = {}
    for sensor in sensors(root=root, target=target, targets=targets):
        path: Path = Path(sensor.function.__code__.co_filename)
        result[sensor.name] = {
            "description": sensor.description,
            "function": sensor.function.__name__,
            "code_hash": hashlib.sha256(path.read_bytes()).hexdigest(),
            "when": asdict(sensor.when) if sensor.when is not None else None,
            "targets": sensor.targets,
            "default_status": sensor.default_status,
            "minimum_interval_seconds": sensor.minimum_interval_seconds,
            "timeout_seconds": sensor.timeout_seconds,
            "on_resume": sensor.on_resume,
        }
    return result
