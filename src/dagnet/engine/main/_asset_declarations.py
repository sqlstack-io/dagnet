"""Check the whole project before dispatching the first asset."""

from collections.abc import Callable, Iterable

from dagnet.artifacts.exceptions import ArtifactError
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.main.read_check_definition import read_check_definition
from dagnet.python_nodes.main.read_discover_definition import read_discover_definition
from dagnet.python_nodes.main.read_factory_definition import read_factory_definition
from dagnet.python_nodes.models import (
    AssetDefinition,
    CheckDefinition,
    DiscoverDefinition,
    FactoryDefinition,
)


def asset_declarations(
    functions: Iterable[Callable[..., object]],
) -> list[tuple[Callable[..., object], AssetDefinition | CheckDefinition]]:
    assets: list[tuple[Callable[..., object], AssetDefinition | CheckDefinition]] = []
    errors: list[str] = []
    for function in functions:
        for kind, attribute in (
            ("hook", "__sqlbuild_hook__"),
            ("loader", "__sqlbuild_loader__"),
        ):
            attached: object | None = getattr(function, attribute, None)
            if attached is not None:
                name: str = getattr(attached, "name", function.__name__)
                errors.append(f"{name}: @{kind} is not supported by dgn build yet")
        for kind, read in (
            ("discover", read_discover_definition),
            ("factory", read_factory_definition),
        ):
            node: DiscoverDefinition | FactoryDefinition | None = read(function)
            if node is not None:
                errors.append(f"{node.name}: @{kind} is not supported by dgn build yet")
        asset: AssetDefinition | None = read_asset_definition(function)
        check: CheckDefinition | None = read_check_definition(function)
        if check is not None:
            if check.targets:
                errors.append(
                    f"{check.name}: targets is not supported by dgn build yet"
                )
            assets.append((function, check))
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
