"""Build local assets or preview tracked cleanup."""

import json
import os
import shutil
import signal
import sys
from collections.abc import Callable
from dataclasses import asdict
from types import SimpleNamespace

from dagnet._native import parse_cli_arguments, project_environment
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.cli.constants import APPROVAL, ENV_FILE, EXCLUDE_PATTERNS, JANITOR
from dagnet.cli.main._build import build_assets
from dagnet.cli.main._project import configure_project
from dagnet.janitor.main.run_janitor import run_janitor
from dagnet.janitor.models import Candidate, Policy
from dagnet.provider.exceptions import ProviderSetupError, ProviderTeardownError
from dagnet.python_nodes.main.execution_limit_seconds import execution_limit_seconds
from dagnet.runtime.execution_limits.exceptions import (
    CommandTerminated,
    ExecutionDurationLimitError,
)
from dagnet.runtime.execution_limits.main.execution_deadline_scope import (
    execution_deadline_scope,
)


def dgn() -> int:
    label: str = "Command"
    try:
        fields, status = parse_cli_arguments(
            sys.argv[1:], shutil.get_terminal_size().columns, sys.stderr.isatty()
        )
        if status is not None:
            return status
        args: SimpleNamespace = SimpleNamespace(**fields)
        label = args.command.title()
        args = configure_project(args)
        target: dict = args.config["targets"][args.target]
        pairs, warning = project_environment(
            args.project.parent,
            target.get(ENV_FILE, args.config.get(ENV_FILE)),
            args.target if ENV_FILE in target else None,
        )
        if warning:
            print(warning, file=sys.stderr)
        for name, value in pairs or ():
            if name in os.environ and os.environ[name] != value:
                print(
                    f"{name}: env_file value used; the environment's differs",
                    file=sys.stderr,
                )
            os.environ[name] = value
        if args.command == JANITOR:
            return _cleanup(args)
        duration: str | None = target.get("execution_limits", {}).get("max_duration")
        seconds: int | None = (
            execution_limit_seconds(duration) if isinstance(duration, str) else None
        )
        if duration is not None and seconds is None:
            raise ArtifactError("Expected a positive execution_limits.max_duration")
        with execution_deadline_scope(
            max_duration_seconds=seconds,
            max_duration=duration,
            target_name=args.target,
            remediation=None,
        ):
            previous: signal.Handlers | Callable | None = signal.signal(
                signal.SIGTERM, _terminate
            )
            try:
                return build_assets(args)
            finally:
                signal.signal(signal.SIGTERM, previous or signal.SIG_DFL)
    except ExecutionDurationLimitError:
        print(
            f"{label} failed: maximum duration {duration} exceeded for {args.target}",
            file=sys.stderr,
        )
        return 1
    except KeyboardInterrupt as error:
        print(f"{label} cancelled.", file=sys.stderr)
        return 128 + (
            signal.SIGTERM if isinstance(error, CommandTerminated) else signal.SIGINT
        )
    except (OSError, ValueError, ProviderSetupError, ProviderTeardownError) as error:
        print(f"{label} failed: {error}", file=sys.stderr)
        return 1


def _terminate(*_: object) -> None:
    raise CommandTerminated("terminated by SIGTERM")


def _cleanup(args: SimpleNamespace) -> int:
    policy: Policy = Policy.model_validate(args.config.get("janitor", {}))
    if not policy.enabled:
        raise ArtifactError("Set enabled = true under [janitor] to allow cleanup")
    target: str = args.target
    if args.job is not None:
        overrides: dict = args.job_config["janitor"]
        unknown: set[str] = overrides.keys() - {
            "retention_days",
            "archive_retention_days",
            "exclude_patterns",
        }
        if unknown:
            raise ArtifactError(f"Unsupported janitor settings: {sorted(unknown)}")
        exclusions: tuple[str, ...] = policy.exclude_patterns
        policy = Policy.model_validate({**policy.model_dump(), **overrides})
        if EXCLUDE_PATTERNS in overrides:
            policy.exclude_patterns += exclusions
    print(f"Inspecting artifacts for {target}...", file=sys.stderr)
    store: BlobStore = open_artifact_store(
        project=args.project, target=target, config=args.config
    )
    scanned, incomplete = store.scan() if args.scan_store else (0, [])
    for upload in incomplete:
        print(
            f"Incomplete upload for run {upload.run_id}: {store.uri}/{upload.prefix} "
            f"({upload.age_seconds}s old, {upload.size_bytes} bytes). "
            "Left untouched. Retry with a new run ID.",
            file=sys.stderr,
        )

    def approve(candidates: tuple[Candidate, ...]) -> bool:
        for candidate in candidates:
            print(f"{candidate.action} {store.uri}/{candidate.prefix}", file=sys.stderr)
        if args.auto_approve:
            return True
        if args.json or not sys.stdin.isatty():
            return False
        print("Apply these actions? [y/N] ", file=sys.stderr, end="", flush=True)
        return sys.stdin.readline().strip().lower() in APPROVAL

    preview, applied = run_janitor(
        store=store, policy=policy, approve=approve, job=args.job
    )
    if args.json:
        print(
            json.dumps(
                {
                    "store": store.uri,
                    "indexed": scanned,
                    "incomplete_uploads": [asdict(upload) for upload in incomplete],
                    "candidates": [asdict(c) for c in preview],
                    "applied": applied,
                }
            )
        )
    print(
        f"Cleanup complete: {applied} of {len(preview)} actions applied.",
        file=sys.stderr,
    )
    return 0
