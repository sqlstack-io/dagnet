"""Compile the asset graph without opening an artifact store or a worker."""

from collections.abc import Callable, Iterable
from graphlib import TopologicalSorter

from dagnet.artifacts.exceptions import ArtifactError
from dagnet.engine.classes.asset_selection import AssetSelection
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.models import AssetDefinition
from dagnet.resources.main.plan_resources import plan_resources
from dagnet.resources.models import ResourcePlan, Resources


class AssetPlan:
    def __init__(self) -> None:
        self.functions: dict[str, Callable[..., object]] = {}
        self.parents: dict[str, list[str]] = {}

    def plan(
        self,
        *,
        functions: Iterable[Callable[..., object]],
        selection: str | None,
        profiles: dict[str, Resources],
        overrides: list[str],
    ) -> dict[str, ResourcePlan]:
        definitions: dict[str, AssetDefinition] = {}
        for function in functions:
            definition: AssetDefinition | None = read_asset_definition(function)
            if definition is None:
                continue
            name: str = definition.name
            if name in self.functions or definition.for_each or definition.targets:
                raise ArtifactError(f"Duplicate or non-static asset: {name}")
            self.functions[name] = function
            definitions[name] = definition
            self.parents[name] = []
            for dependency in definition.depends_on:
                parent: AssetDefinition | None = (
                    read_asset_definition(dependency) if callable(dependency) else None
                )
                if parent is None:
                    raise ArtifactError(f"Expected a local asset dependency for {name}")
                self.parents[name].append(parent.name)
        if not self.functions:
            raise ArtifactError("No assets found in project.py")
        graph: AssetSelection = AssetSelection(
            definitions=definitions, parents=self.parents
        )
        selected: set[str] = (
            set(definitions) if selection is None else graph.select(selection)
        )
        if not selected:
            raise ArtifactError("Empty asset selection")
        for key in selected:
            if not selected.issuperset(self.parents[key]):
                raise ArtifactError(f"Include upstream dependencies with +{key}")
        self.order: tuple[str, ...] = tuple(
            key
            for key in TopologicalSorter(self.parents).static_order()
            if key in selected
        )
        self.graph = graph
        self.successors = graph.children
        self.requests = plan_resources(
            declarations={key: definitions[key].resources for key in self.order},
            profiles=profiles,
            overrides=overrides,
            select=graph.select,
        )
        return self.requests
