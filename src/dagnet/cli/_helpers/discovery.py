"""Discover project nodes and providers using source-only imports."""

import importlib
import inspect
import sys
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from pathlib import Path
from types import ModuleType

from dagnet.artifacts.exceptions import ArtifactError
from dagnet.cli.constants import PACKAGE_INIT
from dagnet.provider.classes.provider import Provider
from dagnet.provider.models import DiscoveredProvider
from dagnet.runtime.user_code.main.register_user_code_root import (
    register_user_code_root,
)


@contextmanager
def project_imports(root: Path) -> Iterator[None]:
    register_user_code_root(root)
    previous: list[str] = sys.path.copy()
    sys.path.insert(0, str(root))
    try:
        yield
    finally:
        sys.path[:] = previous


def project_modules(*, root: Path, folder: str) -> Iterator[ModuleType]:
    for path in sorted((root / folder).rglob("*.py")):
        if path.name == PACKAGE_INIT:
            continue
        name: str = ".".join(path.relative_to(root).with_suffix("").parts)
        try:
            module: ModuleType = importlib.import_module(name)
        except Exception as error:
            raise ArtifactError(f"Failed to import {path}: {error}") from error
        yield module


def node_functions(root: Path) -> Iterator[Callable[..., object]]:
    for module in project_modules(root=root, folder="python/nodes"):
        for _, value in inspect.getmembers(module, inspect.isfunction):
            if value.__module__ == module.__name__:
                yield value


def project_providers(root: Path) -> tuple[DiscoveredProvider, ...]:
    found: dict[str, DiscoveredProvider] = {}
    for module in project_modules(root=root, folder="python/providers"):
        for _, cls in inspect.getmembers(module, inspect.isclass):
            if (
                cls.__module__ != module.__name__
                or not issubclass(cls, Provider)
                or inspect.isabstract(cls)
            ):
                continue
            name: str = cls.name()
            if name in found:
                raise ArtifactError(f"Duplicate provider: {name}")
            found[name] = DiscoveredProvider(name=name, provider_class=cls)
    return tuple(found.values())
