"""Read declarations in the location's project interpreter without executing assets."""

import hashlib
import sys
import tomllib
from contextlib import redirect_stdout
from pathlib import Path
from types import SimpleNamespace

from dagnet.cli._helpers.dag_document import dag_document
from dagnet.cli._helpers.discover_plan import discover_plan
from dagnet.cli._helpers.discovery import project_imports
from dagnet.cli._helpers.sensors import sensor_definitions
from dagnet.cli.constants import DAG
from dagnet.cli.main._project import configure_project
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.snapshots.constants import DEFAULT, ROLES
from dagnet.snapshots.exceptions import SnapshotError


def compile_snapshot(*, name: str, target: str) -> dict:
    with redirect_stdout(sys.stderr), project_imports(Path.cwd()):
        args: SimpleNamespace = configure_project(
            SimpleNamespace(command=DAG, target=target, vars={})
        )
        plan, _ = discover_plan(args)
        result: dict = dag_document(args=args, plan=plan)
        hashes: dict[str, str] = {}
        for node in result["nodes"]:
            path: str = node["path"]
            if path not in hashes:
                hashes[path] = hashlib.sha256(
                    (args.project.parent / path).read_bytes()
                ).hexdigest()
            node["source_hash"] = hashes[path]
            node["depends_on"] = [f"asset:{key}" for key in plan.parents[node["name"]]]
        result.update(_declarations(args=args, plan=plan))
        roles: Path = Path("roles.toml")
        if name == DEFAULT and roles.is_file():
            document: dict = tomllib.loads(roles.read_text(encoding="utf-8"))
            if set(document) != {ROLES}:
                raise SnapshotError("Expected [roles.<name>] in roles.toml")
            result[ROLES] = document[ROLES]
            for role in result[ROLES].values():
                for grant in role["grants"]:
                    grant["resolved_nodes"] = {
                        selector: _selection(
                            plan=plan, args=args, select=selector, exclude=""
                        )
                        for selector in grant["nodes"]
                    }
    return result


def _selection(
    *, plan: AssetPlan, args: SimpleNamespace, select: str, exclude: str
) -> list[str]:
    selected: AssetPlan = AssetPlan(
        plan.functions.values(),
        select=select,
        exclude=exclude,
        no_audits=False,
        target=args.target,
        targets=set(args.config["targets"]),
    )
    return [f"asset:{key}" for key in selected.order] + [
        f"check:{key}" for key in selected.check_order
    ]


def _declarations(*, args: SimpleNamespace, plan: AssetPlan) -> dict:
    result: dict = {}
    root: Path = args.project.parent / "orchestration"
    for folder in ("jobs", "schedules", "calendars", "job_groups"):
        declarations: dict = {}
        for path in sorted((root / folder).rglob("*.toml")):
            declaration: dict = tomllib.loads(path.read_text(encoding="utf-8"))
            key: str = declaration["name"]
            if key in declarations:
                raise SnapshotError(f"Duplicate declaration: {key}")
            declarations[key] = declaration
        result[folder] = declarations
    targets: set[str] = set(args.config["targets"])
    result["sensors"] = sensor_definitions(
        root=args.project.parent, target=args.target, targets=targets
    )
    jobs: dict = result["jobs"]
    authored: set[str] = set(jobs)
    for name, job in list(jobs.items()):
        job.pop("name")
        if not _for_target(f"Job {name}", job, args=args, targets=targets):
            del jobs[name]
            continue
        if not job.get("select"):
            raise SnapshotError(f"Missing select in {name}")
        job["selection"] = _selection(
            plan=plan, args=args, select=job["select"], exclude=job.get("exclude", "")
        )
        _move_schedule(name, job, result["schedules"])
    groups: dict = result["job_groups"]
    for name, group in list(groups.items()):
        group.pop("name")
        if name in authored:
            raise SnapshotError(f"Job group {name}: a job has the same name")
        members: list = group.get("jobs", [])
        if not members or len(set(members)) != len(members):
            raise SnapshotError(f"Job group {name}: list each member job once")
        if unknown := sorted(set(members) - authored):
            raise SnapshotError(f"Job group {name}: no job declares {unknown}")
        if not _for_target(f"Job group {name}", group, args=args, targets=targets):
            del groups[name]
            continue
        group["jobs"] = [member for member in members if member in jobs]
        if not group["jobs"]:
            del groups[name]
            continue
        _move_schedule(name, group, result["schedules"])
    return result


def _for_target(
    label: str, declaration: dict, *, args: SimpleNamespace, targets: set[str]
) -> bool:
    allowed: set[str] = set(declaration.get("targets", []))
    if allowed - targets:
        raise SnapshotError(f"{label}: unknown targets {sorted(allowed - targets)}")
    return not allowed or args.target in allowed


def _move_schedule(name: str, declaration: dict, schedules: dict) -> None:
    schedule: dict | None = declaration.pop("schedule", None)
    if schedule is None:
        return
    if name in schedules:
        raise SnapshotError(f"Duplicate schedule: {name}")
    schedules[name] = {
        "description": declaration["description"],
        "job_key": name,
        "targets": sorted(declaration.get("targets", [])),
        "schedule": {
            "kind": "cron",
            "expression": schedule.pop("cron"),
            "timezone": schedule.pop("timezone", "UTC"),
        },
        **schedule,
    }
