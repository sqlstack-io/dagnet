"""Resolve the project, active target and named job before opening a store."""

from types import SimpleNamespace

from dagnet._native import named_jobs
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.cli._helpers.build_settings import build_settings, override_jobs, read_files
from dagnet.cli._helpers.load_environment import load_environment
from dagnet.cli._helpers.orchestration import target_groups
from dagnet.cli.constants import CHECK, CLONE, DAG, DEBUG, JANITOR


def configure_project(args: SimpleNamespace) -> SimpleNamespace:
    target: str | None
    args, target = read_files(args)
    janitor: bool = args.command == JANITOR
    if args.command == DAG:
        args.target = getattr(args, "target", None)
        args.select = []
        args.exclude = []
    args.job_config = {}
    args.job_nodes = ({}, {})
    args.job_retries = {}
    args.job_resources = {}
    args.reuse_jobs = set()
    if not janitor:
        args.job = None
    elif args.job is not None:
        args.job_config = _read_job(
            jobs=args.declarations["jobs"], name=args.job, janitor=True
        )
        targets: list[str] = args.job_config.get("targets", [])
        if targets and target not in targets:
            if args.target is None and len(targets) == 1:
                target = targets[0]
            else:
                raise ArtifactError(f"Job {args.job} does not list target {target}")
    if not target:
        raise ArtifactError("Set default_target or pass --target")
    if target not in args.config.get("targets", {}):
        raise ArtifactError(f"error[E001] Unknown target: {target}")
    args.target = target
    if args.command not in (DEBUG, DAG, CHECK, JANITOR):
        args = _select_jobs(args)
    args.env_names = load_environment(args=args, target=args.config["targets"][target])
    if janitor or args.command == DEBUG:
        return args
    return build_settings(args)


def _select_jobs(args: SimpleNamespace) -> SimpleNamespace:
    jobs: dict = args.declarations["jobs"]
    active: dict = {
        name: job
        for name, job in jobs.items()
        if not job.get("targets") or args.target in job["targets"]
    }
    groups, _ = target_groups(
        groups=args.declarations["job_groups"],
        jobs=active,
        authored=set(jobs),
        target=args.target,
        targets=set(args.config["targets"]),
    )
    members: dict = {name: group["jobs"] for name, group in groups.items()}
    select, selected = named_jobs(" ".join(args.select), set(active), members)
    exclude, excluded = named_jobs(" ".join(args.exclude), set(active), members)
    args.select = [select]
    args.exclude = [exclude]
    if selected and args.job_settings:
        args.reuse_jobs = {
            name for name in selected if active[name].get("settings", {}).get("reuse")
        }
        args.job_resources = {
            name: active[name].get("settings", {}).get("resources", [])
            for name in sorted(selected)
        }
    scoped: set[str] = override_jobs(args=args, active=active, members=members)
    requested: dict = {
        name: _read_job(jobs=active, name=name, janitor=False)
        for name in sorted(selected | excluded | scoped)
    }
    args.job_nodes = (
        {
            name: (job["select"], job.get("exclude", ""), name in selected)
            for name, job in requested.items()
        },
        members,
    )
    if not selected:
        return args
    first: str = min(selected)
    if len(selected) == 1:
        args.job = first
    args.job_config = requested[first]
    if args.job_settings:
        args.job_retries = {
            name: (retry["attempts"], retry.get("delay_seconds", 0))
            for name in selected
            if (retry := requested[name].get("retry"))
        }

        def shared_settings(name: str) -> dict:
            settings: dict = requested[name].get("settings", {}).copy()
            settings.pop("resources", None)
            settings.pop("reuse", None)
            return settings

        for name in sorted(selected - {first}):
            if shared_settings(name) != shared_settings(first):
                raise ArtifactError(
                    f"Jobs {first} and {name} set different build settings; use --no-job-settings"
                )
    return args


def _read_job(*, jobs: dict, name: str, janitor: bool) -> dict:
    if name not in jobs:
        raise ArtifactError(f"error[S007] Unknown job: {name}")
    job: dict = jobs[name]
    if CLONE in job or janitor != (JANITOR in job):
        raise ArtifactError(f"Wrong job type for {name}")
    if not janitor and not job.get("select"):
        raise ArtifactError(f"Missing select in {name}")
    return job
