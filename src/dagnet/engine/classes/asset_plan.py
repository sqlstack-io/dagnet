"""Discover assets and select an execution order without opening the output store."""

from collections.abc import Callable, Iterable

from dagnet._native import asset_order
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.models import AssetDefinition


class AssetPlan:
    def __init__(
        self,
        *,
        functions: Iterable[Callable[..., object]],
        select: list[str],
        exclude: tuple[str, ...],
    ) -> None:
        self.functions: dict[str, Callable[..., object]] = {}
        self.parents: dict[str, list[str]] = {}
        tags: dict[str, tuple[str, ...]] = {}
        for function in functions:
            definition: AssetDefinition | None = read_asset_definition(function)
            if definition is None:
                continue
            name: str = definition.name
            if name in self.functions or definition.for_each or definition.targets:
                raise ArtifactError(f"Duplicate or non-static asset: {name}")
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
            raise ArtifactError("No assets found in project.py")
        for key, parents in self.parents.items():
            for upstream in parents:
                if upstream not in self.functions:
                    raise ArtifactError(f"Missing dependency {upstream} for {key}")
        self.order: tuple[str, ...] = tuple(
            asset_order(
                list(self.parents.items()), tags, " ".join(select), " ".join(exclude)
            )
        )
