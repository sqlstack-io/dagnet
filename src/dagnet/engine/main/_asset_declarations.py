"""Check the whole project before dispatching the first asset."""

from collections.abc import Callable, Iterable

from dagnet.artifacts.exceptions import ArtifactError
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.main.read_check_definition import read_check_definition
from dagnet.python_nodes.main.read_discover_definition import read_discover_definition
from dagnet.python_nodes.main.read_factory_definition import read_factory_definition
from dagnet.python_nodes.main.read_hook_definition import read_hook_definition
from dagnet.python_nodes.main.read_loader_definition import read_loader_definition
from dagnet.python_nodes.models import (
    AssetDefinition,
    CheckDefinition,
    DiscoverDefinition,
    LoaderDefinition,
    FactoryDefinition,
    HookDefinition,
)


def asset_declarations(
    functions: Iterable[Callable[..., object]],
) -> list[tuple[Callable[..., object], AssetDefinition]]:
    assets: list[tuple[Callable[..., object], AssetDefinition]] = []
    errors: list[str] = []
    for function in functions:
        for kind, read in (
            ("check", read_check_definition),
            ("discover", read_discover_definition),
            ("loader", read_loader_definition),
            ("factory", read_factory_definition),
            ("hook", read_hook_definition),
        ):
            node: (
                CheckDefinition
                | DiscoverDefinition
                | LoaderDefinition
                | FactoryDefinition
                | HookDefinition
                | None
            ) = read(function)
            if node is not None:
                errors.append(f"{node.name}: @{kind} is not supported by dgn build yet")
        asset: AssetDefinition | None = read_asset_definition(function)
        if asset is None:
            continue
        for parameter, declared in (
            ("retry", asset.retry is not None),
            ("cancel_grace", asset.cancel_grace is not None),
            ("for_each", asset.for_each is not None),
            ("targets", bool(asset.targets)),
        ):
            if declared:
                errors.append(
                    f"{asset.name}: {parameter} is not supported by dgn build yet"
                )
        assets.append((function, asset))
    if errors:
        raise ArtifactError("\n".join(errors))
    return assets
