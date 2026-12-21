"""Resolve job settings before per-run resource overrides."""

import argparse
import runpy
import tomllib
from pathlib import Path

from pydantic import TypeAdapter

from dagnet.artifacts.main.component import component
from dagnet.engine.classes.asset_build import AssetBuild
from dagnet.engine.constants import JOB
from dagnet.resources.exceptions import ResourceError
from dagnet.resources.models import Resources


def plan_assets(*, args: argparse.Namespace, build: AssetBuild) -> None:
    with args.project.open("rb") as stream:
        profiles: dict = tomllib.load(stream).get("resources", {}).get("profiles", {})
    selection: list[str] = []
    overrides: list[str] = []
    for token in args.selection:
        if token.startswith(f"{JOB}:"):
            job: dict = _job(
                project=args.project, name=component(token.partition(":")[2])
            )
            selection.append(job["select"])
            if not args.no_job_settings:
                overrides.extend(
                    TypeAdapter(list[str]).validate_python(
                        job.get("settings", {}).get("resources", [])
                    )
                )
        else:
            selection.append(token)
    project: dict[str, object] = runpy.run_path(
        str(args.project.with_name("project.py"))
    )
    build.plan(
        functions=(value for value in project.values() if callable(value)),
        selection=" ".join(selection) if selection else None,
        profiles=TypeAdapter(dict[str, Resources]).validate_python(profiles),
        overrides=overrides + args.resources,
    )


def _job(*, project: Path, name: str) -> dict:
    path: Path = project.parent / "orchestration" / "jobs" / f"{name}.toml"
    with path.open("rb") as stream:
        job: dict = tomllib.load(stream)
    if job.get("name", name) != name or not isinstance(job.get("select"), str):
        raise ResourceError(f"Invalid job selection: {name}")
    return job
