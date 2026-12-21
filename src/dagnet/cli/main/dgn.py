"""Build local assets or preview tracked cleanup."""

import json
import shutil
import sys
import tomllib
from dataclasses import asdict
from pathlib import Path
from types import SimpleNamespace

from dagnet._native import launch
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.cli.constants import APPROVAL, JANITOR
from dagnet.cli.main._build import build_assets
from dagnet.cli.main._publication import publication
from dagnet.cli.main._server import start_server
from dagnet.janitor.main.run_janitor import run_janitor
from dagnet.janitor.models import Candidate, JanitorJob, Policy
from dagnet.resources.main.run_worker import run_worker


def dgn() -> int:
    try:
        return launch(
            sys.argv[1:],
            (shutil.get_terminal_size().columns, sys.stderr.isatty()),
            {
                "build_assets": build_assets,
                "_cleanup": _cleanup,
                "publication": publication,
                "start_server": start_server,
                "run_worker": _worker,
            },
        )
    except (OSError, ArtifactError, ValueError) as error:
        label: str = "Cleanup" if sys.argv[1] == JANITOR else sys.argv[1].title()
        print(f"{label} failed: {error}", file=sys.stderr)
        return 1


def _worker(*, project: str, target: str, idle_shutdown: str | None) -> int:
    run_worker(project=Path(project), target=target, idle_shutdown=idle_shutdown)
    return 0


def _cleanup(**values: object) -> int:
    args: SimpleNamespace = SimpleNamespace(**values)
    args.project = Path(args.project)
    with args.project.open("rb") as stream:
        policy: Policy = Policy.model_validate(tomllib.load(stream).get("janitor", {}))
    if not policy.enabled:
        raise ArtifactError("Set enabled = true under [janitor] to allow cleanup")
    target: str = args.target
    if args.job is not None:
        job: JanitorJob | None = policy.jobs.get(args.job)
        if job is None:
            raise ArtifactError(f"Unknown janitor job: {args.job}")
        target = job.target
        policy.exclude_patterns += job.exclude_patterns
    print(f"Inspecting artifacts for {target}...", file=sys.stderr)
    store: BlobStore = open_artifact_store(project=args.project, target=target)
    scanned, incomplete = store.scan() if args.scan_store else (0, [])
    for upload in incomplete:
        print(
            f"Incomplete upload for run {upload.run_id}: {store.uri}/{upload.prefix} "
            f"({upload.age_seconds}s old, {upload.size_bytes} bytes). "
            "Left untouched. Retry with a new run ID.",
            file=sys.stderr,
        )

    def approve(candidates: tuple[Candidate, ...]) -> bool:
        for candidate in candidates:
            print(f"{candidate.action} {store.uri}/{candidate.prefix}", file=sys.stderr)
        if args.auto_approve:
            return True
        if args.json or not sys.stdin.isatty():
            return False
        print("Apply these actions? [y/N] ", file=sys.stderr, end="", flush=True)
        return sys.stdin.readline().strip().lower() in APPROVAL

    preview, applied = run_janitor(
        store=store, policy=policy, approve=approve, job=args.job
    )
    if args.json:
        print(
            json.dumps(
                {
                    "store": store.uri,
                    "indexed": scanned,
                    "incomplete_uploads": [asdict(upload) for upload in incomplete],
                    "candidates": [asdict(c) for c in preview],
                    "applied": applied,
                }
            )
        )
    print(
        f"Cleanup complete: {applied} of {len(preview)} actions applied.",
        file=sys.stderr,
    )
    return 0
