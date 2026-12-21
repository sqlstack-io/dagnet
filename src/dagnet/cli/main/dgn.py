"""Preview tracked cleanup before requesting confirmation."""

import argparse
import json
import sys
import tomllib
from dataclasses import asdict
from pathlib import Path

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.cli.constants import APPROVAL
from dagnet.janitor.main.run_janitor import run_janitor
from dagnet.janitor.models import Candidate, JanitorJob, Policy


def dgn() -> int:
    parser: argparse.ArgumentParser = argparse.ArgumentParser(prog="dgn")
    command: argparse.ArgumentParser = parser.add_subparsers(required=True).add_parser(
        "janitor"
    )
    command.add_argument("--project", type=Path, default=Path("dagnet.toml"))
    target: argparse._MutuallyExclusiveGroup = command.add_mutually_exclusive_group(
        required=True
    )
    target.add_argument("--target")
    target.add_argument("--job")
    command.add_argument("--auto-approve", action="store_true")
    command.add_argument("--scan-store", action="store_true")
    command.add_argument("--json", action="store_true")
    args: argparse.Namespace = parser.parse_args()
    try:
        return _cleanup(args)
    except (OSError, ArtifactError, ValueError) as error:
        print(f"Cleanup failed: {error}", file=sys.stderr)
        return 1


def _cleanup(args: argparse.Namespace) -> int:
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
    scanned: int = store.rebuild_index() if args.scan_store else 0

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
