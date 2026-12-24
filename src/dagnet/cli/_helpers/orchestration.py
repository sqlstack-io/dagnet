"""Keep the jobs and job groups a target runs, and turn their schedules into triggers."""

from collections.abc import Callable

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
