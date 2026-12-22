"""Resolve the project, active target and named job before opening a store."""

import tomllib
from pathlib import Path
from types import SimpleNamespace

from dagnet._native import effective_config_vars
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.cli.constants import CLONE, JANITOR


def configure_project(args: SimpleNamespace) -> SimpleNamespace:
    root: Path = Path(getattr(args, "project_dir", ".")).resolve()
    args.project = root / "dagnet_project.toml"
    args.config = tomllib.loads(args.project.read_text(encoding="utf-8"))
    local: Path = root / "dagnet_local.toml"
    if local.is_file():
        args.config = _overlay(
            config=args.config, local=tomllib.loads(local.read_text(encoding="utf-8"))
        )
    janitor: bool = args.command == JANITOR
    if not janitor:
        names: list[str] = [s[4:] for s in args.select if s.startswith("job:")]
        if names and len(args.select) != 1:
            raise ArtifactError("Expected one job selector")
        args.job = names[0] if names else None
    job: dict = (
        {} if args.job is None else _read_job(root=root, name=args.job, janitor=janitor)
    )
    args.job_config = job
    targets: list[str] = job.get("targets", [])
    target: str | None = args.target or args.config.get("default_target")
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
    if janitor:
        return args
    settings: dict = job.get("settings", {}) if args.job_settings else {}
    unknown: set[str] = settings.keys() - {"vars"}
    if unknown:
        raise ArtifactError(
            f"Unsupported job settings for {args.job}: {sorted(unknown)}"
        )
    if job:
        args.select = [job["select"]]
        if job.get("exclude"):
            args.exclude.append(job["exclude"])
    args.vars = effective_config_vars(
        [
            args.config.get("vars", {}),
            args.config["targets"][target].get("vars", {}),
            settings.get("vars", {}),
            args.vars,
        ]
    )

    return args


def _overlay(*, config: dict, local: dict) -> dict:
    for key, value in local.items():
        if isinstance(value, dict) and isinstance(config.get(key), dict):
            config[key] = _overlay(config=config[key], local=value)
        else:
            config[key] = value

    return config


def _read_job(*, root: Path, name: str, janitor: bool) -> dict:
    matches: list[dict] = []
    for path in sorted((root / "orchestration/jobs").rglob("*.toml")):
        job: dict = tomllib.loads(path.read_text(encoding="utf-8"))
        if job.get("name") == name:
            matches.append(job)
    if not matches:
        raise ArtifactError(f"Unknown job: {name}")
    if len(matches) > 1:
        raise ArtifactError(f"Duplicate job: {name}")
    job = matches[0]
    if CLONE in job or janitor != (JANITOR in job):
        raise ArtifactError(f"Wrong job type for {name}")
    if not janitor and not job.get("select"):
        raise ArtifactError(f"Missing select in {name}")
    return job
