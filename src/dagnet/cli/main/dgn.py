"""Build local assets or preview tracked cleanup."""

import os
import shutil
import signal
import sys
from collections.abc import Callable
from pathlib import Path
from types import SimpleNamespace

from dagnet._native import dispatch_cli_arguments, init_project, project_environment
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.cli.constants import (
    DEBUG,
    ENV_FILE,
    INIT,
    JANITOR,
)
from dagnet.cli.main._build import build_assets
from dagnet.cli.main._cleanup import cleanup
from dagnet.cli.main._debug import debug_project
from dagnet.cli.main._project import configure_project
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
        fields, status = dispatch_cli_arguments(
            sys.argv[1:], shutil.get_terminal_size().columns, sys.stderr.isatty()
        )
        if status is not None:
            return status
        args: SimpleNamespace = SimpleNamespace(**fields)
        label = args.command.title()
        if args.command == INIT:
            return _init(args)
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
        if args.command == DEBUG:
            return debug_project(args=args, env_names=[k for k, _ in pairs or ()])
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
    print(f"Created project {init_project(root)} in {root}.")
    return 0


def _terminate(*_: object) -> None:
    raise CommandTerminated("terminated by SIGTERM")
