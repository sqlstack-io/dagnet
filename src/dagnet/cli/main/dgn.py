"""Build local assets or preview tracked cleanup."""

import signal
import sys
from collections.abc import Callable
from importlib.metadata import version
from pathlib import Path
from types import SimpleNamespace

from dagnet._native import init_project
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.cli._helpers.run_outcomes import run_process_report, upstream_verdicts
from dagnet.cli.constants import (
    DEBUG,
    INIT,
    JANITOR,
    LOCATION_WORKER,
    PUBLISH,
)
from dagnet.cli.main._build import build_assets
from dagnet.cli.main._cleanup import cleanup
from dagnet.cli.main._debug import debug_project
from dagnet.cli.main._location import publication_command
from dagnet.cli.main._project import configure_project
from dagnet.cli.main._run_process import dispatch_command
from dagnet.provider.exceptions import ProviderSetupError, ProviderTeardownError
from dagnet.python_nodes.main.execution_limit_seconds import execution_limit_seconds
from dagnet.runtime.execution_limits.exceptions import (
    CommandTerminated,
    ExecutionDurationLimitError,
)
from dagnet.runtime.execution_limits.main.execution_deadline_scope import (
    execution_deadline_scope,
)


def dgn(*, claim: dict | None = None) -> int:
    label: str = "Command"
    try:
        fields, status = dispatch_command()
        if status is not None:
            return status
        args: SimpleNamespace = SimpleNamespace(**fields)
        label = args.command.title()
        if args.command == INIT:
            return _init(args)
        if args.command in (PUBLISH, LOCATION_WORKER):
            return publication_command(args)
        args.report = run_process_report() if claim is not None else None
        args.upstream = upstream_verdicts(claim)
        if claim is not None:
            args.claim = claim
            args.job_settings = not claim.get("no_job_settings", False)
        args = configure_project(args)
        target: dict = args.config["targets"][args.target]
        if args.command == DEBUG:
            return debug_project(args=args, env_names=args.env_names)
        if args.command == JANITOR:
            return cleanup(args)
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


def _init(args: SimpleNamespace) -> int:
    root: Path = Path(getattr(args, "project_dir", ".")).resolve()
    print(f"Creating project in {root}...", file=sys.stderr)
    nodes: Path = root / "python/nodes"
    for directory in (nodes.parent, nodes):
        if directory.is_symlink() or directory.is_junction():
            raise ArtifactError(f"Cannot create a project through a directory link: {directory}")
    name: str = init_project(root)
    project: Path = root / "pyproject.toml"
    if not project.exists():
        with project.open("x", encoding="utf-8") as stream:
            stream.write(
                '[project]\nname = "dagnet-project"\nversion = "0.1.0"\n'
                'requires-python = ">=3.12"\n'
                f'dependencies = ["dagnet=={version("dagnet")}"]\n'
            )
    if not any(nodes.rglob("*.py")):
        with (nodes / "orders.py").open("x", encoding="utf-8") as stream:
            stream.write(
                "from dagnet.assets import asset\n\n\n@asset()\ndef orders(ctx):\n"
                '    """Return a sample order."""\n    return {"order_id": 1}\n'
            )
    print(f"Created project {name} in {root}.")
    print("Run `uv lock` in the project directory, then `dgn dev`.")
    return 0


def _terminate(*_: object) -> None:
    raise CommandTerminated("terminated by SIGTERM")
