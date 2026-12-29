"""Load probes once from the worker's configuration, not from published projects."""

import inspect
import json
import os
import runpy
import stat
from contextlib import ExitStack
from pathlib import Path
from uuid import UUID, uuid4

import psutil
from filelock import FileLock

from dagnet.python_nodes.constants import GPU
from dagnet.resources._helpers import mps
from dagnet.resources._helpers.devices import cpu, nvidia
from dagnet.resources.classes.lease_binder import LeaseBinder
from dagnet.resources.classes.resource_probe import ResourceProbe
from dagnet.resources.constants import ENV_SEPARATOR, EXCLUSIVE, MPS, NUL, WHOLE_GPU
from dagnet.resources.exceptions import InventoryError
from dagnet.resources.models import BoundEnvironment, ResourceLease, ResourceUnit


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

    def __init__(
        self,
        *,
        paths: list[str],
        labels: dict[str, str],
        sharing: str = EXCLUSIVE,
        max_shares_per_gpu: int = 2,
    ) -> None:
        if sharing not in {EXCLUSIVE, MPS}:
            raise InventoryError('Set hardware.nvidia.sharing to "exclusive" or "mps"')
        self.max_shares = max_shares_per_gpu if sharing == MPS else 0
        self.labels = labels
        self.probes: list[ResourceProbe] = []
        self.binders: dict[str, LeaseBinder] = {}
        probes: dict[str, str] = dict.fromkeys(
            ("cpu", "gpu", "memory", "gpu_memory"), "built-in"
        )
        binders: dict[str, str] = probes.copy()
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
                            or not issubclass(cls, (ResourceProbe, LeaseBinder))
                        ):
                            continue
                        kind: object = getattr(cls, "kind", None)
                        if not isinstance(kind, str) or not kind.strip():
                            raise InventoryError(
                                f"{cls.__name__} needs a resource kind"
                            )
                        sources: dict[str, str] = (
                            binders if issubclass(cls, LeaseBinder) else probes
                        )
                        if kind in sources:
                            raise InventoryError(
                                f"Resource kind {kind} already defined by {sources[kind]}"
                            )
                        sources[kind] = str(path)
                        if issubclass(cls, LeaseBinder):
                            self.binders[kind] = cls()
                        else:
                            self.probes.append(cls())
                except Exception as error:
                    raise InventoryError(
                        f"Cannot load hardware probe or binder from {path}: {error}"
                    ) from error

    @staticmethod
    def check_source(path: Path) -> None:
        for source in (path, *path.parents):
            info: os.stat_result = source.lstat()
            if stat.S_ISLNK(info.st_mode):
                raise InventoryError(
                    f"Hardware paths cannot be symbolic links: {source}"
                )
            if hasattr(os, "geteuid"):
                shared: int = info.st_mode & (stat.S_IWGRP | stat.S_IWOTH)
                if info.st_uid not in (0, os.geteuid()) or (
                    shared and (source == path or not info.st_mode & stat.S_ISVTX)
                ):
                    raise InventoryError(
                        f"Use an operator-only hardware path: {source}"
                    )

    def bind(self, *, devices: list[dict], cleanup: ExitStack) -> dict[str, str]:
        """The supervisor owns cleanup even if a later binding fails."""
        leases: list[ResourceLease] = [ResourceLease(**device) for device in devices]
        cards: list[ResourceLease] = [lease for lease in leases if lease.kind == GPU]
        env: dict[str, str] = (
            {"CUDA_VISIBLE_DEVICES": ",".join(card.unit_id for card in cards)}
            if cards
            else {}
        )
        if len(cards) == 1 and cards[0].amount_microunits < WHOLE_GPU:
            card: ResourceLease = cards[0]
            if not self.max_shares or card.attributes.get("sharing") != MPS:
                raise InventoryError("Fractional GPUs require NVIDIA MPS")
            env["CUDA_MPS_ACTIVE_THREAD_PERCENTAGE"] = str(
                card.amount_microunits // 10_000
            )
            env["CUDA_MPS_PINNED_DEVICE_MEM_LIMIT"] = (
                f"{card.unit_id}={card.memory_bytes >> 20}M"
            )
        for lease in leases:
            if lease.kind == GPU:
                continue
            binder: LeaseBinder | None = self.binders.get(lease.kind)
            if binder is None:
                raise InventoryError(f"No binder for {lease.kind}")
            cleanup.callback(binder.cleanup, lease)
            bound: BoundEnvironment = binder.bind(lease)
            for name, value in bound.env.items():
                if (
                    not isinstance(name, str)
                    or not name
                    or ENV_SEPARATOR in name
                    or not isinstance(value, str)
                    or NUL in name + value
                ):
                    raise InventoryError(f"Invalid environment for {lease.kind}")
                name.encode("utf-8")
                value.encode("utf-8")
                key: str = name.upper() if psutil.WINDOWS else name
                if env.setdefault(key, value) != value:
                    raise InventoryError(
                        f"Conflicting device environment variable: {name}"
                    )
        return env

    def read(self) -> str:
        cards: list[ResourceUnit] = nvidia()
        shared: set[str] = mps.probe() if self.max_shares and cards else set()
        units: list[ResourceUnit] = [cpu()]
        for card in cards:
            if card.unit_id in shared:
                attributes: dict[str, str] = card.attributes | {
                    "sharing": "mps",
                    "max_shares_per_gpu": str(self.max_shares),
                }
                units.append(
                    card.model_copy(
                        update={"divisible": True, "attributes": attributes}
                    )
                )
            else:
                units.append(card)
        for probe in self.probes:
            for unit in probe.probe():
                if unit.kind != probe.kind:
                    raise InventoryError(f"Probe for {probe.kind} returned {unit.kind}")
                units.append(unit)
        if len({unit.unit_id for unit in units}) != len(units):
            raise InventoryError("Duplicate hardware unit ID on this host")
        return json.dumps([unit.reading(self.labels) for unit in units])
