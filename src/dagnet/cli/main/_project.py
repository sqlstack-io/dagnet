"""Resolve the project, active target and named job before opening a store."""

from types import SimpleNamespace

from dagnet.artifacts.exceptions import ArtifactError
from dagnet.cli._helpers.build_settings import build_settings, read_files
from dagnet.cli.constants import CHECK, CLONE, DAG, DEBUG, JANITOR


def configure_project(args: SimpleNamespace) -> SimpleNamespace:
    target: str | None
    args, target = read_files(args)
    janitor: bool = args.command == JANITOR
    if args.command == DAG:
        args.target = getattr(args, "target", None)
        args.select = []
        args.exclude = []
    if args.command in (DEBUG, DAG, CHECK):
        args.job = None
    elif not janitor:
        names: list[str] = [s[4:] for s in args.select if s.startswith("job:")]
        if names and len(args.select) != 1:
            raise ArtifactError("Expected one job selector")
        args.job = names[0] if names else None
    job: dict = (
        {}
        if args.job is None
        else _read_job(jobs=args.declarations["jobs"], name=args.job, janitor=janitor)
    )
    args.job_config = job
    targets: list[str] = job.get("targets", [])
    if targets and target not in targets:
        if janitor and args.target is None and len(targets) == 1:
            target = targets[0]
        else:
            raise ArtifactError(f"Job {args.job} does not list target {target}")
    if not target:
        raise ArtifactError("Set default_target or pass --target")
    if target not in args.config.get("targets", {}):
        raise ArtifactError(f"Unknown target: {target}")
    args.target = target
    if janitor or args.command == DEBUG:
        return args
    return build_settings(args)


def _read_job(*, jobs: dict, name: str, janitor: bool) -> dict:
    if name not in jobs:
        raise ArtifactError(f"Unknown job: {name}")
    job: dict = jobs[name]
    if CLONE in job or janitor != (JANITOR in job):
        raise ArtifactError(f"Wrong job type for {name}")
    if not janitor and not job.get("select"):
        raise ArtifactError(f"Missing select in {name}")
    return job
