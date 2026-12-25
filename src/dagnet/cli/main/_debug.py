"""Report project and provider readiness without printing setting values."""

import json
import platform
import sys
from contextlib import redirect_stdout
from pathlib import Path
from types import SimpleNamespace

from dagnet._native import project_report
from dagnet.cli._helpers.discovery import (
    project_imports,
    project_providers,
    provider_settings,
    unset_settings,
)
from dagnet.provider.models import DiscoveredProvider


def _settings(provider: DiscoveredProvider) -> list[tuple[str, bool]]:
    unset: set[str] = unset_settings(provider)
    return [
        (row["env"], row["env"] not in unset)
        for row in provider_settings(provider.provider_class)
        if row["required"]
    ]


def debug_project(*, args: SimpleNamespace, env_names: list[str]) -> int:
    root: Path = args.project.parent
    print(f"Checking project for {args.target}...", file=sys.stderr)
    with redirect_stdout(sys.stderr), project_imports(root):
        providers: list[tuple[str, list[tuple[str, bool]]]] = [
            (p.name, _settings(p)) for p in project_providers(root)
        ]
    report: str = project_report(
        (root, args.config.get("name", root.name)),
        (platform.python_version(), sys.executable, platform.platform()),
        providers,
        (env_names, args.verbose),
    )
    if args.json:
        print(report)
    else:
        data: dict = json.loads(report)
        for section in ("runtime", "configuration", "providers"):
            for line in data[section]:
                print(
                    f"{line['label']}: {line['message']} {line.get('status', '')} {line.get('status_message', '')}".rstrip()
                )
    print("Project check complete.", file=sys.stderr)
    return 0
