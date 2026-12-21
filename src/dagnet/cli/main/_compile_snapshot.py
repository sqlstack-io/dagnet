"""Run in a location's frozen project interpreter, never in the server."""

import argparse
import json
import sys
import tomllib
from contextlib import redirect_stdout
from pathlib import Path

from pydantic import TypeAdapter

from dagnet.cli.main._plan import _job, plan_assets
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.resources.models import ResourcePlan
from dagnet.snapshots.constants import DEFAULT


def compile_snapshot() -> None:
    project: Path = Path("dagnet.toml")
    args: argparse.Namespace = argparse.Namespace(
        project=project, selection=[], resources=[], no_job_settings=False
    )
    plan: AssetPlan = AssetPlan()
    with redirect_stdout(sys.stderr):
        plan_assets(args=args, build=plan)
    root: Path = project.parent / "orchestration"
    jobs: dict[str, dict] = {}
    for source in sorted((root / "jobs").glob("*.toml")):
        job: dict = _job(project=project, name=source.stem)
        jobs[source.stem] = {
            "declaration": job,
            "assets": sorted(plan.graph.select(job["select"])),
        }
    declarations: dict[str, dict] = {}
    for folder in ("schedules", "sensors", "calendars", "job_groups"):
        declarations[folder] = {
            path.stem: tomllib.loads(path.read_text())
            for path in sorted((root / folder).glob("*.toml"))
        }
    roles: Path = Path("roles.toml")
    if sys.argv[1] == DEFAULT and roles.is_file():
        declarations["roles"] = tomllib.loads(roles.read_text())
    result: dict = {
        "order": plan.order,
        "parents": plan.parents,
        "tags": {
            name: definition.tags for name, definition in plan.graph.definitions.items()
        },
        "requests": TypeAdapter(dict[str, ResourcePlan]).dump_python(
            plan.requests, mode="json", exclude_none=True
        ),
        "jobs": jobs,
        "declarations": declarations,
    }
    print(json.dumps(result, default=str, allow_nan=False))
