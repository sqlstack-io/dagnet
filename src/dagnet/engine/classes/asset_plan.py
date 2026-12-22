"""Resolve asset selection without running nodes or opening a store."""

from collections.abc import Callable, Iterable

from dagnet._native import asset_order
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.engine.main._asset_declarations import asset_declarations
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.models import AssetDefinition


class AssetPlan:
    def __init__(
        self, functions: Iterable[Callable[..., object]], *, select: str, exclude: str
    ) -> None:
        self.functions: dict[str, Callable[..., object]] = {}
        self.parents: dict[str, list[str]] = {}
        tags: dict[str, tuple[str, ...]] = {}
        for function, definition in asset_declarations(functions):
            name: str = definition.name
            if name in self.functions:
                raise ArtifactError(f"Duplicate asset: {name}")
            self.functions[name] = function
            tags[name] = definition.tags
            self.parents[name] = []
            for dependency in definition.depends_on:
                parent: AssetDefinition | None = (
                    read_asset_definition(dependency) if callable(dependency) else None
                )
                if parent is None:
                    raise ArtifactError(f"Expected a local asset dependency for {name}")
                self.parents[name].append(parent.name)
        if not self.functions:
            raise ArtifactError("No assets found under python/nodes/")
        self.successors: dict[str, list[str]] = {key: [] for key in self.functions}
        for key, parents in self.parents.items():
            for upstream in parents:
                if upstream not in self.successors:
                    raise ArtifactError(f"Missing dependency {upstream} for {key}")
                self.successors[upstream].append(key)
        self.order: list[str] = asset_order(
            list(self.parents.items()), tags, select, exclude
        )
        selected: set[str] = set(self.order)
        for key in self.order:
            if not selected.issuperset(self.parents[key]):
                raise ArtifactError(f"Include upstream dependencies with +{key}")
