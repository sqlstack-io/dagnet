"""Resolve the build layers before planning."""

from types import SimpleNamespace

from dagnet._native import effective_config_vars
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.cli.constants import CHECK, DAG, PLAN


def build_settings(args: SimpleNamespace) -> SimpleNamespace:
    job: dict = args.job_config
    settings: dict = job.get("settings", {}) if job and args.job_settings else {}
    target: dict = args.config["targets"][args.target]
    if args.command in (CHECK, DAG):
        args.no_audits = False
        args.concurrency = 1
        args.fail_fast = False
        args.no_cache = True
    elif args.command != PLAN:
        args.concurrency = args.concurrency or settings.get(
            "concurrency",
            target.get(
                "concurrency", args.config.get("settings", {}).get("concurrency", 1)
            ),
        )
        if type(args.concurrency) is not int or args.concurrency < 1:
            raise ArtifactError("settings.concurrency must be >= 1")
    unknown: set[str] = settings.keys() - {"vars", "concurrency"}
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
            target.get("vars", {}),
            settings.get("vars", {}),
            args.vars,
        ]
    )

    return args
