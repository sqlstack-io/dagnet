"""Discover project nodes and providers using source-only imports, and describe the providers a snapshot publishes from their classes, so no setting value leaves the location."""

import importlib
import inspect
import json
import sys
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from pathlib import Path
from types import ModuleType, UnionType
from typing import Annotated, Literal, Union, get_args, get_origin

from pydantic import AliasChoices, AliasPath, ValidationError
from pydantic.fields import FieldInfo

from dagnet._native import provider_variables
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.cli.constants import MISSING, PACKAGE_INIT, SECRET_TYPE_MARKER
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.provider.classes.provider import Provider
from dagnet.provider.models import DiscoveredProvider
from dagnet.runtime.user_code.main.register_user_code_root import (
    register_user_code_root,
)


_CONTEXT_PARAMETERS: frozenset[str] = frozenset({"ctx", "context", "_ctx"})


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


def providers_document(
    *,
    root: Path,
    plan: AssetPlan,
    providers: tuple[DiscoveredProvider, ...],
    nodes: set[str],
) -> list[dict]:
    """Each provider's class, file, settings and the snapshot's assets and checks that take it. The compile sees none of the location's environment, so no setting is flagged unset; `dgn debug` on the location reports those."""

    rows: list[dict] = []
    for provider in providers:
        cls: type[Provider] = provider.provider_class
        used_by: list[tuple[str, str]] = [
            (kind, name)
            for kind, name in _consumers(plan=plan, provider=provider)
            if f"{kind}:{name}" in nodes
        ]
        rows.append(
            {
                "name": provider.name,
                "class": f"{cls.__module__}.{cls.__qualname__}",
                "description": inspect.cleandoc(cls.__doc__ or ""),
                "path": Path(inspect.getfile(cls)).relative_to(root).as_posix(),
                "settings": provider_settings(cls),
                "used_by": [{"kind": kind, "name": name} for kind, name in used_by],
                "nodes": sorted(f"{kind}:{name}" for kind, name in used_by),
            }
        )
    return rows


def _consumers(
    *, plan: AssetPlan, provider: DiscoveredProvider
) -> list[tuple[str, str]]:
    """Assets and checks with a parameter named after the provider or annotated with its class."""

    found: list[tuple[str, str]] = []
    for name, function in plan.functions.items():
        for parameter in inspect.signature(function).parameters.values():
            annotation: object = parameter.annotation
            typed: bool = isinstance(annotation, type) and issubclass(
                annotation, provider.provider_class
            )
            if parameter.name not in _CONTEXT_PARAMETERS and (
                parameter.name == provider.name or typed
            ):
                found.append(("check" if name in plan.checks else "asset", name))
                break
    return found


def provider_settings(cls: type[Provider]) -> list[dict]:
    """Each declared field with the variable it is read from, read from the class alone."""

    fields: list[dict] = [
        {"name": name, "alias": _alias(info.validation_alias or info.alias)}
        for name, info in cls.model_fields.items()
    ]
    declaration: dict = {
        key: cls.model_config.get(key)
        for key in ("env_prefix", "case_sensitive", "env_prefix_target")
    }
    names: list[str] = provider_variables(json.dumps({**declaration, "fields": fields}))
    rows: list[dict] = []
    for env, field in zip(names, fields, strict=True):
        info: FieldInfo = cls.model_fields[field["name"]]
        type_name: str = _annotation_text(info.annotation)
        rows.append(
            {
                "name": field["name"],
                "type": type_name,
                "required": info.is_required(),
                "secret": SECRET_TYPE_MARKER in type_name,
                "env": env,
                "description": info.description,
            }
        )
    return rows


def unset_settings(provider: DiscoveredProvider) -> set[str]:
    """The variables of the required settings this environment leaves unset; an otherwise invalid setting is an error."""

    unset: set[str] = set()
    try:
        provider.provider_class()
    except ValidationError as error:
        for issue in error.errors(include_input=False):
            if issue["type"] != MISSING or len(issue["loc"]) != 1:
                raise ArtifactError(
                    f"Invalid settings for provider {provider.name}"
                ) from None
            unset.add(str(issue["loc"][0]))
    unset_envs: set[str] = set()
    cls: type[Provider] = provider.provider_class
    for row in provider_settings(cls):
        alias: str | None = _alias(
            cls.model_fields[row["name"]].validation_alias
            or cls.model_fields[row["name"]].alias
        )
        if row["required"] and unset.intersection((row["name"], alias, row["env"])):
            unset_envs.add(row["env"])
    return unset_envs


def _alias(alias: object) -> str | None:
    """The first environment variable an alias names: an `AliasChoices` choice or path head."""

    if isinstance(alias, AliasChoices | AliasPath):
        alias = next(iter(alias.convert_to_aliases()), None)
        if isinstance(alias, list):
            alias = next(iter(alias), None)
    return alias if isinstance(alias, str) else None


def _annotation_text(annotation: object) -> str:
    """An annotation as a reader writes it: `SecretStr | None`, `list[str]` or `Literal['gzip']`."""

    if annotation is None or annotation is type(None):
        return "None"
    origin: object = get_origin(annotation)
    arguments: tuple[object, ...] = get_args(annotation)
    if origin is None or not arguments:
        if isinstance(annotation, type):
            return annotation.__name__
        return str(annotation).replace("typing.", "")
    if origin is Annotated:
        return _annotation_text(arguments[0])
    if origin is Literal:
        return f"Literal[{', '.join(repr(argument) for argument in arguments)}]"
    parts: list[str] = [_annotation_text(argument) for argument in arguments]
    if origin is Union or origin is UnionType:
        return " | ".join(parts)
    name: str = (
        origin.__name__
        if isinstance(origin, type)
        else str(origin).replace("typing.", "")
    )
    return f"{name}[{', '.join(parts)}]"
