"""Load probes once from the worker's configuration, not from published projects."""

import inspect
import json
import os
import runpy
import stat
from pathlib import Path
from uuid import UUID, uuid4

from filelock import FileLock

from dagnet.resources._helpers.devices import cpu, nvidia
from dagnet.resources.classes.resource_probe import ResourceProbe
from dagnet.resources.exceptions import InventoryError
from dagnet.resources.models import ResourceUnit


class HostInventory:
    @staticmethod
    def host_id() -> str:
        root: Path = Path(os.environ.get("XDG_STATE_HOME", ""))
        if not root.is_absolute():
            root = Path.home() / ".local" / "state"
        path: Path = root / "dagnet" / "host_id"
        path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        with FileLock(str(path) + ".lock", timeout=5):
            if not path.exists():
                pending: Path = path.with_suffix(".tmp")
                pending.write_text(str(uuid4()), encoding="ascii")
                pending.replace(path)
            return str(UUID(path.read_text(encoding="ascii").strip()))

    def __init__(self, *, paths: list[str], labels: dict[str, str]) -> None:
        self.labels = labels
        self.probes: list[ResourceProbe] = []
        sources: dict[str, str] = dict.fromkeys(
            ("cpu", "gpu", "memory", "gpu_memory"), "built-in"
        )
        for directory in paths:
            root: Path = Path(directory)
            if not root.is_absolute() or not root.is_dir():
                raise InventoryError(f"Expected an absolute hardware folder: {root}")
            self.check_source(root)
            for path in sorted(root.glob("*.py")):
                self.check_source(path)
                if not path.is_file():
                    raise InventoryError(f"Expected a regular hardware file: {path}")
                try:
                    namespace: dict[str, object] = runpy.run_path(
                        str(path), run_name=str(path)
                    )
                    for cls in namespace.values():
                        if (
                            not inspect.isclass(cls)
                            or cls.__module__ != str(path)
                            or not issubclass(cls, ResourceProbe)
                        ):
                            continue
                        kind: object = getattr(cls, "kind", None)
                        if not isinstance(kind, str) or not kind.strip():
                            raise InventoryError(
                                f"{cls.__name__} needs a resource kind"
                            )
                        if kind in sources:
                            raise InventoryError(
                                f"Resource kind {kind} already defined by {sources[kind]}"
                            )
                        sources[kind] = str(path)
                        self.probes.append(cls())
                except Exception as error:
                    raise InventoryError(
                        f"Cannot load hardware probe from {path}: {error}"
                    ) from error

    @staticmethod
    def check_source(path: Path) -> None:
        for source in (path, *path.parents):
            info: os.stat_result = source.lstat()
            if stat.S_ISLNK(info.st_mode):
                raise InventoryError(f"Hardware paths cannot be symbolic links: {source}")
            if hasattr(os, "geteuid"):
                shared: int = info.st_mode & (stat.S_IWGRP | stat.S_IWOTH)
                if info.st_uid not in (0, os.geteuid()) or (
                    shared and (source == path or not info.st_mode & stat.S_ISVTX)
                ):
                    raise InventoryError(f"Use an operator-only hardware path: {source}")

    def read(self) -> str:
        units: list[ResourceUnit] = [cpu(), *nvidia()]
        for probe in self.probes:
            for unit in probe.probe():
                if unit.kind != probe.kind:
                    raise InventoryError(f"Probe for {probe.kind} returned {unit.kind}")
                units.append(unit)
        if len({unit.unit_id for unit in units}) != len(units):
            raise InventoryError("Duplicate hardware unit ID on this host")
        return json.dumps([unit.reading(self.labels) for unit in units])
