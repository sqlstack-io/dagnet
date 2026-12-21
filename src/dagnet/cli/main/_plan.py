"""Resolve job selections before applying explicit command-line parameter values."""

import runpy
import tomllib
from pathlib import Path

from pydantic import TypeAdapter

from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.component import component
from dagnet.cli.constants import JOB_PREFIX
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.resources.models import Resources


def _job(*, project: Path, name: str) -> dict:
    path: Path = project.parent / "orchestration" / "jobs" / f"{component(name)}.toml"
    if not path.is_file():
        raise ArtifactError(f"Unknown job: {name}")
    with path.open("rb") as stream:
        definition: dict = tomllib.load(stream)
    expression: object = definition.get("select")
    if (
        definition.get("name", name) != name
        or not isinstance(expression, str)
        or not expression.strip()
    ):
        raise ArtifactError(f"Invalid job selection: {name}")
    return definition


def _profiles(project: Path) -> dict[str, Resources]:
    with project.open("rb") as stream:
        profiles: dict = tomllib.load(stream).get("resources", {}).get("profiles", {})
    return TypeAdapter(dict[str, Resources]).validate_python(profiles)


def plan_assets(
    *,
    project: Path,
    select: tuple[str, ...],
    exclude: tuple[str, ...],
    job: str | None,
    job_settings: bool,
    resources: tuple[str, ...],
) -> tuple[AssetPlan, dict]:
    params: dict = {}
    overrides: list[str] = []
    selection: list[str] = []
    if job is not None:
        select = (*select, f"{JOB_PREFIX}{job}")
    for token in (*select, *exclude):
        if not token.strip():
            raise ArtifactError("Empty asset selector")
    for token in select:
        if not token.startswith(JOB_PREFIX):
            selection.append(token)
            continue
        name: str = token.removeprefix(JOB_PREFIX)
        definition: dict = _job(project=project, name=name)
        selection.append(definition["select"])
        if job_settings:
            settings: object = definition.get("settings", {})
            if not isinstance(settings, dict) or not isinstance(
                settings.get("params", {}), dict
            ):
                raise ArtifactError(f"Invalid job settings: {name}")
            params.update(settings.get("params", {}))
            overrides.extend(
                TypeAdapter(list[str]).validate_python(settings.get("resources", []))
            )
    profiles: dict[str, Resources] = _profiles(project)
    module: dict = runpy.run_path(str(project.with_name("project.py")))
    return AssetPlan(
        functions=(value for value in module.values() if callable(value)),
        select=selection,
        exclude=exclude,
        profiles=profiles,
        overrides=[*overrides, *resources],
    ), params
