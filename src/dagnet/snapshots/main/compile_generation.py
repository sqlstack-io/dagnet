"""Compile a verified checkout in its frozen environment outside the control plane."""

import json
from pathlib import Path
from uuid import UUID

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.snapshots.main._run_isolated import run_isolated
from dagnet.snapshots.main.prepare_generation import prepare_generation
from dagnet.snapshots.models import Bundle


def compile_generation(
    *,
    store: BlobStore,
    location: UUID,
    snapshot: UUID,
    name: str,
    target: str,
    bundle: Bundle,
) -> dict:
    project, interpreter, env = prepare_generation(
        store=store, location=location, snapshot=snapshot, bundle=bundle
    )
    output: str = run_isolated(
        command=[
            str(interpreter),
            "-I",
            "-B",
            "-c",
            "import sys,json; sys.path.append(sys.argv[1]); from dagnet.cli.main._compile_snapshot import compile_snapshot; print(json.dumps(compile_snapshot(name=sys.argv[2],target=sys.argv[3]),default=str,allow_nan=False))",
            str(Path(__file__).resolve().parents[3]),
            name,
            target,
        ],
        project=project,
        env=env,
    )
    return json.loads(output)
