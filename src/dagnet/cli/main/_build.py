"""Run the asset graph and report version bindings."""

import hashlib
import importlib
import inspect
import json
import sys
from collections.abc import Callable, Iterator
from contextlib import redirect_stdout
from pathlib import Path
from types import ModuleType, SimpleNamespace

from uuid6 import uuid7

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.cli.constants import PACKAGE_INIT, PLAN
from dagnet.engine.classes.asset_build import AssetBuild
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.runtime.user_code.main.register_user_code_root import (
    register_user_code_root,
)


def _functions(root: Path) -> Iterator[Callable[..., object]]:
    register_user_code_root(root)
    sys.path.insert(0, str(root))
    try:
        for path in sorted((root / "python/nodes").rglob("*.py")):
            if path.name == PACKAGE_INIT:
                continue
            name: str = ".".join(path.relative_to(root).with_suffix("").parts)
            try:
                module: ModuleType = importlib.import_module(name)
            except Exception as error:
                raise ArtifactError(f"Failed to import {path}: {error}") from error
            for _, value in inspect.getmembers(module, inspect.isfunction):
                if value.__module__ == module.__name__:
                    yield value
    finally:
        sys.path.pop(0)


def build_assets(args: SimpleNamespace) -> int:
    print(f"Planning assets for {args.target}...", file=sys.stderr)
    with redirect_stdout(sys.stderr):
        plan: AssetPlan = AssetPlan(
            _functions(args.project.parent),
            select=" ".join(args.select),
            exclude=" ".join(args.exclude),
        )
    print(f"Plan complete: {len(plan.order)} assets.", file=sys.stderr)
    if args.command == PLAN:
        print(
            json.dumps({"assets": plan.order}) if args.json else "\n".join(plan.order)
        )
        return 0
    print(f"Building assets for {args.target}...", file=sys.stderr)
    store: BlobStore = open_artifact_store(
        project=args.project, target=args.target, config=args.config
    )
    build: AssetBuild = AssetBuild(
        store=store,
        run_id=uuid7(),
        vars=args.vars,
        reuse=args.reuse,
        config_fingerprint=hashlib.sha256(
            json.dumps(args.config, sort_keys=True, default=str).encode()
            + b"\0"
            + args.target.encode()
        ).hexdigest(),
    )
    with redirect_stdout(sys.stderr):
        build.build(plan)
    _report(build=build, as_json=args.json)
    return 0


def _report(*, build: AssetBuild, as_json: bool) -> None:
    outputs: dict[str, dict[str, object]] = {}
    for key, version in build.results.items():
        uri: str = f"{build.store.uri}/{version_prefix(version)}"
        cached: bool = version.run_id != build.run_id
        outputs[key] = {"uri": uri, "cached": cached}
        if not as_json:
            print(f"{key} {'cached' if cached else 'built'} {uri}")
    if as_json:
        print(json.dumps({"run_id": str(build.run_id), "assets": outputs}))
    print(f"Build complete: {len(outputs)} assets.", file=sys.stderr)
