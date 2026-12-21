"""Run in a location's frozen project interpreter, never in the server."""

import json
import sys
import tomllib
from contextlib import redirect_stdout
from pathlib import Path

from pydantic import TypeAdapter

from dagnet.cli.main._plan import _job, plan_assets
from dagnet.resources.models import ResourcePlan
from dagnet.snapshots.constants import DEFAULT


def compile_snapshot() -> None:
    project: Path = Path("dagnet.toml")
    with redirect_stdout(sys.stderr):
        plan, _ = plan_assets(
            project=project,
            select=(),
            exclude=(),
            job=None,
            job_settings=True,
            resources=(),
        )
    root: Path = project.parent / "orchestration"
    jobs: dict[str, dict] = {}
    for source in sorted((root / "jobs").glob("*.toml")):
        job: dict = _job(project=project, name=source.stem)
        jobs[source.stem] = {
            "declaration": job,
            "assets": sorted(plan.select(job["select"])),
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
        "tags": plan.tags,
        "requests": TypeAdapter(dict[str, ResourcePlan]).dump_python(
            plan.requests, mode="json", exclude_none=True
        ),
        "jobs": jobs,
        "declarations": declarations,
    }
    print(json.dumps(result, default=str, allow_nan=False))
