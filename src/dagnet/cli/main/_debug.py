"""Report project and provider readiness without printing setting values."""

import json
import platform
import sys
from contextlib import redirect_stdout
from pathlib import Path
from types import SimpleNamespace

from pydantic import AliasChoices, AliasPath, ValidationError

from dagnet._native import project_report, provider_variables
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.cli._helpers.discovery import project_imports, project_providers
from dagnet.cli.constants import MISSING
from dagnet.provider.classes.provider import Provider
from dagnet.provider.models import DiscoveredProvider


def _settings(provider: DiscoveredProvider) -> list[tuple[str, bool]]:
    cls: type[Provider] = provider.provider_class
    fields: list[dict] = []
    for name, info in cls.model_fields.items():
        if not info.is_required():
            continue
        alias: object = info.validation_alias or info.alias
        if isinstance(alias, AliasChoices | AliasPath):
            alias = next(iter(alias.convert_to_aliases()), None)
            if isinstance(alias, list):
                alias = next(iter(alias), None)
        fields.append({"name": name, "alias": alias})
    declaration: dict = {
        k: cls.model_config.get(k)
        for k in ("env_prefix", "case_sensitive", "env_prefix_target")
    }
    names: list[str] = provider_variables(json.dumps({**declaration, "fields": fields}))
    missing: set[str] = set()
    try:
        cls()
    except ValidationError as error:
        for issue in error.errors(include_input=False):
            if issue["type"] != MISSING or len(issue["loc"]) != 1:
                raise ArtifactError(
                    f"Invalid settings for provider {provider.name}"
                ) from None
            missing.add(str(issue["loc"][0]))
    return [
        (env, not missing.intersection((field["name"], field["alias"], env)))
        for env, field in zip(names, fields, strict=True)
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
