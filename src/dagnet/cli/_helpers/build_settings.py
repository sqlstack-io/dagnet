"""Resolve the build layers before planning."""

import tomllib
from pathlib import Path
from types import SimpleNamespace

from dagnet._native import effective_config_vars, named_jobs, project_limits
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.config_fingerprint import config_fingerprint
from dagnet.cli.constants import CHECK, DAG, PLAN


def require_dependencies(root: Path) -> None:
    if not (root / "pyproject.toml").is_file():
        raise ArtifactError("Missing pyproject.toml. Run `uv init --bare`, then `uv lock`.")
    if not (root / "uv.lock").is_file():
        raise ArtifactError("Missing uv.lock. Run `uv lock` in the project directory.")


def override_jobs(*, args: SimpleNamespace, active: dict, members: dict) -> set[str]:
    """Load jobs named by a scope without selecting them or inheriting their settings."""
    scoped: set[str] = set()
    for values in [*args.job_resources.values(), getattr(args, "resources", [])]:
        for value in values:
            if selector := value.partition("@")[2]:
                _, names = named_jobs(selector, set(active), members)
                scoped.update(names)
    return scoped


def build_settings(args: SimpleNamespace) -> SimpleNamespace:
    job: dict = args.job_config
    settings: dict = job.get("settings", {}) if job and args.job_settings else {}
    target: dict = args.config["targets"][args.target]
    if args.command in (CHECK, DAG):
        args.config_fingerprint = ""
        args.no_audits = False
        args.concurrency = 1
        args.fail_fast = False
        args.no_cache = True
    else:
        require_dependencies(args.project.parent)
        args.config_fingerprint = config_fingerprint(
            config=args.config, target=args.target, root=args.project.parent
        )
    if args.command not in (CHECK, DAG, PLAN):
        args.fail_fast = getattr(args, "fail_fast", False) or settings.get(
            "fail_fast", False
        )
        args.no_cache = getattr(args, "no_cache", False) or settings.get(
            "no_cache", False
        )
        args.concurrency = args.concurrency or settings.get(
            "concurrency",
            target.get(
                "concurrency", args.config.get("settings", {}).get("concurrency", 1)
            ),
        )
        if type(args.concurrency) is not int or args.concurrency < 1:
            raise ArtifactError("settings.concurrency must be >= 1")
    args.vars = effective_config_vars(
        [
            args.config.get("vars", {}),
            target.get("vars", {}),
            settings.get("vars", {}),
            args.vars,
        ]
    )

    return args


def read_files(args: SimpleNamespace) -> tuple[SimpleNamespace, str | None]:
    root: Path = Path(getattr(args, "project_dir", ".")).resolve()
    args.project = root / "dagnet_project.toml"
    project: str = args.project.read_text(encoding="utf-8")
    local: Path = root / "dagnet_local.toml"
    overlay: str | None = local.read_text(encoding="utf-8") if local.is_file() else None
    try:
        overrides: dict = tomllib.loads(overlay or "")
        args.config = _overlay(config=tomllib.loads(project), local=overrides)
    except tomllib.TOMLDecodeError:
        project_limits(project, overlay, [], "")
        raise
    target: str | None = (
        getattr(args, "target", None)
        or overrides.get("target")
        or args.config.get("default_target")
    )
    files: list[tuple[str, str, bool]] = []
    for folder, group in (("jobs", False), ("job_groups", True)):
        for path in sorted((root / "orchestration" / folder).rglob("*.toml")):
            files.append(
                (
                    path.relative_to(root).as_posix(),
                    path.read_text(encoding="utf-8"),
                    group,
                )
            )
    limits: list[dict] = project_limits(project, overlay, files, target or "")
    args.declarations = {"jobs": {}, "job_groups": {}}
    args.sources = {}
    for (path, text, group), pairs in zip(files, limits, strict=True):
        folder: str = "job_groups" if group else "jobs"
        declaration: dict = tomllib.loads(text)
        key: str = declaration["name"]
        if key in args.declarations[folder]:
            raise ArtifactError(f"Duplicate declaration: {key}")
        if pairs:
            declaration["job_concurrency_limits"] = pairs
        args.declarations[folder][key] = declaration
        args.sources[folder, key] = {"source_file": path, "line": 1, "code": text}
    return args, target


def _overlay(*, config: dict, local: dict) -> dict:
    for key, value in local.items():
        if isinstance(value, dict) and isinstance(config.get(key), dict):
            config[key] = _overlay(config=config[key], local=value)
        else:
            config[key] = value

    return config
