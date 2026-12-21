"""Run the asset graph and report version bindings."""

import hashlib
import json
import sys
from contextlib import redirect_stdout
from pathlib import Path

from pydantic import TypeAdapter
from uuid6 import uuid7

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.cli.constants import PLAN
from dagnet.cli.main._plan import plan_assets
from dagnet.engine.classes.asset_build import AssetBuild
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.resources.models import ResourcePlan


def _preview(*, plan: AssetPlan, json_output: bool) -> None:
    requests: dict = TypeAdapter(dict[str, ResourcePlan]).dump_python(
        plan.requests, mode="json", exclude_none=True
    )
    if json_output:
        print(json.dumps({"assets": plan.order, "resources": requests}))
    else:
        for name in plan.order:
            print(name, json.dumps(requests[name]))


def build_assets(
    *,
    command: str,
    project: str,
    selected_target: str,
    json_output: bool,
    no_cache: bool,
    params: str,
    **selection: object,
) -> int:
    print(f"Planning assets for {selected_target}...", file=sys.stderr)
    overrides: object = json.loads(params)
    if not isinstance(overrides, dict):
        raise ArtifactError("--params must be a JSON object")
    config: Path = Path(project)
    with redirect_stdout(sys.stderr):
        plan, defaults = plan_assets(
            project=config,
            **selection,
        )
    print(f"Plan complete: {len(plan.order)} assets.", file=sys.stderr)
    if command == PLAN:
        _preview(plan=plan, json_output=json_output)
        return 0
    print(f"Building assets for {selected_target}...", file=sys.stderr)
    store: BlobStore = open_artifact_store(project=config, target=selected_target)
    build: AssetBuild = AssetBuild(
        store=store,
        project=config.with_name("project.py"),
        run_id=uuid7(),
        params={**defaults, **overrides},
        no_cache=no_cache,
        config_fingerprint=hashlib.sha256(
            config.read_bytes() + b"\0" + selected_target.encode()
        ).hexdigest(),
    )
    with redirect_stdout(sys.stderr):
        build.build(plan)
    _report(build=build, as_json=json_output)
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
