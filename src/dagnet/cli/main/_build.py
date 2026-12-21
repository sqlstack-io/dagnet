"""Run the asset graph and report version bindings."""

import argparse
import hashlib
import json
import runpy
import sys
from contextlib import redirect_stdout

from uuid6 import uuid7

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.engine.classes.asset_build import AssetBuild


def build_assets(args: argparse.Namespace) -> int:
    print(f"Building assets for {args.target}...", file=sys.stderr)
    params: object = json.loads(args.params)
    if not isinstance(params, dict):
        raise ArtifactError("--params must be a JSON object")
    store: BlobStore = open_artifact_store(project=args.project, target=args.target)
    build: AssetBuild = AssetBuild(
        store=store,
        run_id=uuid7(),
        params=params,
        no_cache=args.no_cache,
        config_fingerprint=hashlib.sha256(
            args.project.read_bytes() + b"\0" + args.target.encode()
        ).hexdigest(),
    )
    with redirect_stdout(sys.stderr):
        project: dict[str, object] = runpy.run_path(
            str(args.project.with_name("project.py"))
        )
        build.build(value for value in project.values() if callable(value))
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
