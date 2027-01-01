"""Read declarations in the location's project interpreter without executing assets."""

import sys
import tomllib
from contextlib import redirect_stdout
from pathlib import Path
from types import SimpleNamespace

from dagnet.cli._helpers.dag_document import dag_document, node_sources
from dagnet.cli._helpers.discover_plan import discover_plan
from dagnet.cli._helpers.discovery import project_imports, providers_document
from dagnet.cli._helpers.orchestration import (
    declaration_sources,
    merged_schedules,
    target_groups,
    target_jobs,
)
from dagnet.cli._helpers.sensors import sensor_definitions
from dagnet.cli.constants import DAG, SOURCES
from dagnet.cli.main._project import configure_project
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.provider.models import DiscoveredProvider
from dagnet.snapshots.constants import DEFAULT, ROLES
from dagnet.snapshots.exceptions import SnapshotError


def compile_snapshot(*, name: str, target: str) -> dict:
    with redirect_stdout(sys.stderr), project_imports(Path.cwd()):
        args: SimpleNamespace = configure_project(
            SimpleNamespace(command=DAG, target=target, vars={})
        )
        plan, providers = discover_plan(args)
        result: dict = dag_document(args=args, plan=plan)
        if plan.profiles:
            result["resource_profiles"] = plan.profiles
        result[SOURCES] = node_sources(
            plan=plan, nodes=result["nodes"], root=args.project.parent
        )
        for node in result["nodes"]:
            node["depends_on"] = [f"asset:{key}" for key in plan.parents[node["name"]]]
        result.update(
            _declarations(
                args=args,
                plan=plan,
                providers=providers,
                nodes={node["id"] for node in result["nodes"]},
            )
        )
        roles: Path = Path("roles.toml")
        if name == DEFAULT and roles.is_file():
            document: dict = tomllib.loads(roles.read_text(encoding="utf-8"))
            if set(document) != {ROLES}:
                raise SnapshotError("Expected [roles.<name>] in roles.toml")
            result[ROLES] = document[ROLES]
            for role in result[ROLES].values():
                for grant in role["grants"]:
                    grant["resolved_nodes"] = {
                        selector: _selection(
                            plan=plan, args=args, select=selector, exclude=""
                        )
                        for selector in grant["nodes"]
                    }
    return result


def _selection(
    *, plan: AssetPlan, args: SimpleNamespace, select: str, exclude: str
) -> list[str]:
    selected: AssetPlan = AssetPlan(
        plan.functions.values(),
        select=select,
        exclude=exclude,
        no_audits=False,
        target=args.target,
        targets=set(args.config["targets"]),
        resources=(args.config.get("resource_profiles"), [], {}),
    )
    return [f"asset:{key}" for key in selected.order] + [
        f"check:{key}" for key in selected.check_order
    ]


def _declarations(
    *,
    args: SimpleNamespace,
    plan: AssetPlan,
    providers: tuple[DiscoveredProvider, ...],
    nodes: set[str],
) -> dict:
    result: dict = {}
    if providers:
        result["providers"] = providers_document(
            root=args.project.parent, plan=plan, providers=providers, nodes=nodes
        )
    root: Path = args.project.parent / "orchestration"
    result.update(args.declarations)
    sources: dict[tuple[str, str], dict] = args.sources
    for folder in ("schedules", "calendars"):
        declarations: dict = {}
        for path in sorted((root / folder).rglob("*.toml")):
            text: str = path.read_text(encoding="utf-8")
            declaration: dict = tomllib.loads(text)
            key: str = declaration["name"]
            if key in declarations:
                raise SnapshotError(f"Duplicate declaration: {key}")
            declarations[key] = declaration
            sources[folder, key] = {
                "source_file": path.relative_to(args.project.parent).as_posix(),
                "line": 1,
                "code": text,
            }
        result[folder] = declarations
    targets: set[str] = set(args.config["targets"])
    result["sensors"] = sensor_definitions(
        root=args.project.parent, target=args.target, targets=targets
    )
    jobs, job_schedules = target_jobs(
        jobs=result["jobs"],
        target=args.target,
        targets=targets,
        select=lambda job: _selection(
            plan=plan, args=args, select=job["select"], exclude=job.get("exclude", "")
        ),
    )
    groups, group_schedules = target_groups(
        groups=result["job_groups"],
        jobs=jobs,
        authored=set(result["jobs"]),
        target=args.target,
        targets=targets,
    )
    result["schedules"] = merged_schedules(
        declared=result["schedules"], added=[job_schedules, group_schedules]
    )
    result["jobs"] = jobs
    result["job_groups"] = groups
    result["declarations"] = declaration_sources(
        result=result,
        sources=sources,
        root=args.project.parent,
        target=args.target,
        targets=targets,
    )
    return result
