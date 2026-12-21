"""Load only worker-selected device providers. The control plane receives plain units."""

import json
import runpy
import tomllib
from collections.abc import Iterator
from contextlib import ExitStack, contextmanager
from importlib.metadata import entry_points
from pathlib import Path

from dagnet.provider.classes.provider import Provider
from dagnet.resources.classes.lease_binder import LeaseBinder
from dagnet.resources.classes.resource_probe import ResourceProbe
from dagnet.resources.constants import AUTO, BINDERS, CPU, GPU, PROBES, WHOLE
from dagnet.resources.exceptions import ResourceError
from dagnet.resources.models import GrantedLease, WorkerResources


class WorkerPlugins:
    def __init__(self, path: Path) -> None:
        config: dict = {}
        if path.exists():
            with path.open("rb") as stream:
                config = tomllib.load(stream)
        self.settings = WorkerResources.model_validate(config.get("resources", {}))
        local: list[type] = []
        for directory in self.settings.paths:
            for file in sorted((path.parent / directory).glob("*.py")):
                if not file.name.startswith("_"):
                    module: dict = runpy.run_path(str(file), run_name=file.stem)
                    local.extend(
                        value
                        for value in module.values()
                        if isinstance(value, type)
                        and value.__module__ == module["__name__"]
                    )
        self.probes = self._load(
            base=ResourceProbe, group=PROBES, names=self.settings.probes, local=local
        )
        self.binders = self._load(
            base=LeaseBinder, group=BINDERS, names=self.settings.binders, local=local
        )
        if self.probes.keys() != self.binders.keys():
            raise ResourceError(
                "Each custom resource needs a probe and binder of the same name"
            )

    @staticmethod
    def _load[T: Provider](
        *, base: type[T], group: str, names: list[str], local: list[type]
    ) -> dict[str, T]:
        selected: dict[str, T] = {}
        for name in names:
            if name == AUTO:
                continue
            matches: list[type] = [
                cls for cls in local if issubclass(cls, base) and cls.name() == name
            ]
            matches.extend(ep.load() for ep in entry_points(group=group, name=name))
            if (
                name in selected
                or name in {CPU, GPU}
                or len(matches) != 1
                or not isinstance(matches[0], type)
                or not issubclass(matches[0], base)
                or matches[0].name() != name
            ):
                raise ResourceError(f"Expected one {group} provider named {name}")
            selected[name] = matches[0]()
        return selected

    def probe(self) -> list[dict]:
        units: list[dict] = []
        for kind, probe in self.probes.items():
            for unit in probe.probe():
                if unit.kind != kind:
                    raise ResourceError(f"Probe {kind} returned a {unit.kind} unit")
                units.append(unit.wire())
        return units

    @contextmanager
    def bind(
        self, *, units: str, grants: str, environment: dict[str, str]
    ) -> Iterator[dict[str, str]]:
        bound: dict[str, str] = environment.copy()
        rows: list[dict] = json.loads(grants)
        kinds: dict[str, str] = {
            row["unit_id"]: row["kind"] for row in json.loads(units)
        }
        stack: ExitStack = ExitStack()
        try:
            for kind, binder in self.binders.items():
                leases: tuple[GrantedLease, ...] = tuple(
                    GrantedLease(
                        row["unit_id"],
                        row["amount_micros"] / WHOLE,
                        row["memory_bytes"],
                    )
                    for row in rows
                    if kinds[row["unit_id"]] == kind
                )
                if leases:
                    values: dict[str, str] = stack.enter_context(binder.bind(leases))
                    if bound.keys() & values.keys():
                        raise ResourceError(
                            f"Conflicting environment from binder {kind}"
                        )
                    bound.update(values)
            yield bound
        finally:
            stack.close()
