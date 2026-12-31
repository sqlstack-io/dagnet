"""Compile an immutable copy for a local session without importing project code in the server."""

import json
import os
import sys
from contextlib import chdir
from dataclasses import asdict
from pathlib import Path
from tempfile import TemporaryDirectory
from uuid import uuid4

from dagnet.cli._helpers.build_settings import require_dependencies
from dagnet.cli.constants import PAUSED
from dagnet.cli.main._compile_snapshot import compile_snapshot
from dagnet.snapshots.main.install_bundle import install_bundle
from dagnet.snapshots.main.pack_bundle import pack_bundle
from dagnet.snapshots.models import Bundle


def development_snapshot() -> None:
    try:
        _publish()
    except (OSError, ValueError) as error:
        raise SystemExit(str(error)) from None


def _publish() -> None:
    root: Path = Path.cwd()
    require_dependencies(root)
    objects: Path = root / ".dagnet" / "bundles"
    objects.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=objects) as scratch:
        path: Path = Path(scratch) / "project.tar.zst"
        bundle: Bundle = pack_bundle(root=root, output=path)
        published: Path = objects / f"{bundle.code_hash}.tar.zst"
        os.replace(path, published)
        project: Path = install_bundle(
            source=published,
            expected=bundle,
            store=Path(scratch),
            location=uuid4(),
            snapshot=uuid4(),
        )
        with chdir(project):
            graph: dict = compile_snapshot(name="default", target=sys.argv[1])
    if not graph["nodes"]:
        raise SystemExit("Add an @asset in python/nodes/ before starting dgn dev.")
    if sys.argv[2] == PAUSED:
        for declaration in (*graph["schedules"].values(), *graph["sensors"].values()):
            declaration["default_status"] = PAUSED
    print(
        json.dumps(
            [dict(asdict(bundle), uri=published.as_uri(), dirty=True), graph],
            default=str,
            allow_nan=False,
        )
    )
