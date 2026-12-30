"""Keep the jobs and job groups a target runs, turn their schedules into triggers, and keep each declaration's source."""

import inspect
from collections.abc import Callable
from pathlib import Path

from dagnet.cli._helpers.sensors import sensors
from dagnet.cli.constants import CRON_SCHEDULE_KEYS, UNSTORED_DECLARATION_KEYS
from dagnet.snapshots.exceptions import SnapshotError


def target_jobs(
    *,
    jobs: dict,
    target: str,
    targets: set[str],
    select: Callable[[dict], list[str]],
) -> tuple[dict, dict]:
    """The jobs that run on `target`, each with its resolved selection, and their schedules."""
    kept: dict = {}
    schedules: dict = {}
    for name, job in jobs.items():
        if not _declared_for(label=f"Job {name}", declaration=job, target=target, targets=targets):
            continue
        if not job.get("select"):
            raise SnapshotError(f"Missing select in {name}")
        declaration, schedule = _split_schedule(name=name, declaration=job)
        declaration.pop("retry", None)
        kept[name] = {**declaration, "selection": select(job)}
        schedules = _with_schedule(schedules=schedules, name=name, schedule=schedule)
    return kept, schedules


def target_groups(
    *, groups: dict, jobs: dict, authored: set[str], target: str, targets: set[str]
) -> tuple[dict, dict]:
    """The groups that run on `target`, each listing the members `jobs` keeps there, and their schedules. A group left without members is dropped."""
    kept: dict = {}
    schedules: dict = {}
    for name, group in groups.items():
        members: list = group.get("jobs", [])
        if name in authored:
            raise SnapshotError(f"Job group {name}: a job has the same name")
        if not members or len(set(members)) != len(members):
            raise SnapshotError(f"Job group {name}: list each member job once")
        if unknown := sorted(set(members) - authored):
            raise SnapshotError(f"Job group {name}: no job declares {unknown}")
        label: str = f"Job group {name}"
        running: list = [member for member in members if member in jobs]
        if not _declared_for(label=label, declaration=group, target=target, targets=targets) or not running:
            continue
        declaration, schedule = _split_schedule(name=name, declaration=group)
        if retry := declaration.pop("retry", None):
            declaration["on_failure"] = {
                "retries": retry["attempts"] - 1,
                "retry_delay_seconds": retry.get("delay_seconds", 0),
            }
        kept[name] = {**declaration, "jobs": running}
        schedules = _with_schedule(schedules=schedules, name=name, schedule=schedule)
    return kept, schedules


def merged_schedules(*, declared: dict, added: list[dict]) -> dict:
    """`declared` schedules with those of jobs and groups; two of one name fail."""
    merged: dict = dict(declared)
    for schedules in added:
        for name, schedule in schedules.items():
            merged = _with_schedule(schedules=merged, name=name, schedule=schedule)
    return merged


def _declared_for(*, label: str, declaration: dict, target: str, targets: set[str]) -> bool:
    allowed: set[str] = set(declaration.get("targets", []))
    if allowed - targets:
        raise SnapshotError(f"{label}: unknown targets {sorted(allowed - targets)}")
    return not allowed or target in allowed


def _split_schedule(*, name: str, declaration: dict) -> tuple[dict, dict | None]:
    kept: dict = {
        key: value for key, value in declaration.items() if key not in UNSTORED_DECLARATION_KEYS
    }
    schedule: dict | None = declaration.get("schedule")
    if schedule is None:
        return kept, None
    rest: dict = {key: value for key, value in schedule.items() if key not in CRON_SCHEDULE_KEYS}
    return kept, {
        "description": declaration["description"],
        "job_key": name,
        "targets": sorted(declaration.get("targets", [])),
        "schedule": {
            "kind": "cron",
            "expression": schedule["cron"],
            "timezone": schedule.get("timezone", "UTC"),
        },
        **rest,
    }


def _with_schedule(*, schedules: dict, name: str, schedule: dict | None) -> dict:
    if schedule is None:
        return schedules
    if name in schedules:
        raise SnapshotError(f"Duplicate schedule: {name}")
    return {**schedules, name: schedule}


def declaration_sources(
    *,
    result: dict,
    sources: dict[tuple[str, str], dict],
    root: Path,
    target: str,
    targets: set[str],
) -> dict:
    """The `declarations` document: each kept job's, group's, schedule's and sensor's source by name, a schedule in a job's file sharing it."""
    jobs: dict = {}
    for name, declaration in result["jobs"].items():
        source: dict | None = sources.get(("jobs", name))
        if source is not None:
            jobs[name] = source
            declaration["declared_at"] = {"path": source["source_file"], "line": source["line"]}
    for name in result["job_groups"]:
        group: dict | None = sources.get(("job_groups", name))
        if group is not None:
            jobs[name] = group
    triggers: dict = {}
    for name, schedule in result["schedules"].items():
        found: dict | None = sources.get(("schedules", name)) or jobs.get(schedule.get("job_key", ""))
        if found is not None:
            triggers[name] = found
            schedule["declared_at"] = {"path": found["source_file"], "line": found["line"]}
    for sensor in sensors(root=root, target=target, targets=targets):
        if sensor.name in result["sensors"]:
            lines, line = inspect.getsourcelines(sensor.function)
            triggers[sensor.name] = {
                "source_file": Path(sensor.function.__code__.co_filename).resolve().relative_to(root.resolve()).as_posix(),
                "line": line,
                "code": "".join(lines),
            }
    return {"jobs": jobs, "triggers": triggers}
