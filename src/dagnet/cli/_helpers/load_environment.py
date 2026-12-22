"""Apply project environment files and report overrides."""

import os
import sys
from types import SimpleNamespace

from dagnet._native import project_environment
from dagnet.cli.constants import (
    ENV_FILE,
)


def load_environment(*, args: SimpleNamespace, target: dict) -> list[str]:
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
    return [k for k, _ in pairs or ()]
