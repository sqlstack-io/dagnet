"""Read declarations in the location's project interpreter without executing assets."""

import hashlib
import json
import sys
import tomllib
from contextlib import redirect_stdout
from pathlib import Path
from types import SimpleNamespace

from dagnet.cli._helpers.dag_document import dag_document
from dagnet.cli._helpers.discover_plan import discover_plan
from dagnet.cli._helpers.discovery import project_imports
from dagnet.cli.constants import DAG
from dagnet.cli.main._project import configure_project
from dagnet.snapshots.constants import DEFAULT
from dagnet.snapshots.exceptions import SnapshotError


def compile_snapshot() -> None:
    name, target = sys.argv[2:]
    with redirect_stdout(sys.stderr), project_imports(Path.cwd()):
        args: SimpleNamespace = configure_project(
            SimpleNamespace(command=DAG, target=target, vars={})
        )
        plan, _ = discover_plan(args)
        result: dict = dag_document(args=args, plan=plan)
        hashes: dict[str, str] = {}
        for node in result["nodes"]:
            path: str = node["path"]
            if path not in hashes:
                hashes[path] = hashlib.sha256(
                    (args.project.parent / path).read_bytes()
                ).hexdigest()
            node["source_hash"] = hashes[path]
            node["depends_on"] = [f"asset:{key}" for key in plan.parents[node["name"]]]
        root: Path = args.project.parent / "orchestration"
        for folder in ("jobs", "schedules", "sensors", "calendars", "job_groups"):
            declarations: dict = {}
            for path in sorted((root / folder).rglob("*.toml")):
                declaration: dict = tomllib.loads(path.read_text(encoding="utf-8"))
                key: str = declaration["name"]
                if key in declarations:
                    raise SnapshotError(f"Duplicate declaration: {key}")
                declarations[key] = declaration
            result[folder] = declarations
        roles: Path = Path("roles.toml")
        if name == DEFAULT and roles.is_file():
            result["roles"] = tomllib.loads(roles.read_text(encoding="utf-8"))
    print(json.dumps(result, default=str, allow_nan=False))
