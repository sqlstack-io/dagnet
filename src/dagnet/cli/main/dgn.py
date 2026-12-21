"""Build local assets or preview tracked cleanup."""

import argparse
import json
import sys
import tomllib
from dataclasses import asdict
from pathlib import Path

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.cli.constants import (
    APPROVAL,
    BUILD,
    LOCATION,
    PLAN,
    PUBLISH,
    SERVER,
    WORKER,
)
from dagnet.cli.main._build import build_assets
from dagnet.cli.main._publication import publication
from dagnet.cli.main._server import start_server
from dagnet.janitor.main.run_janitor import run_janitor
from dagnet.janitor.models import Candidate, JanitorJob, Policy
from dagnet.resources.main.run_worker import run_worker


def dgn() -> int:
    parser: argparse.ArgumentParser = argparse.ArgumentParser(prog="dgn")
    commands: argparse._SubParsersAction = parser.add_subparsers(
        required=True, dest="command"
    )
    _commands(commands)
    args: argparse.Namespace = parser.parse_args()
    try:
        if args.command == SERVER:
            start_server(config=args.config)
            return 0
        if args.command in {PUBLISH, LOCATION}:
            return publication(args)
        if args.command in {BUILD, PLAN}:
            return build_assets(args)
        if args.command == WORKER:
            run_worker(
                project=args.project,
                target=args.target,
                idle_shutdown=args.idle_shutdown,
            )
            return 0
        return _cleanup(args)
    except (OSError, ArtifactError, ValueError) as error:
        label: str = (
            args.command.title()
            if args.command in {BUILD, PLAN, WORKER, PUBLISH, LOCATION, SERVER}
            else "Cleanup"
        )
        print(f"{label} failed: {error}", file=sys.stderr)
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


def _commands(commands: argparse._SubParsersAction) -> None:
    for name in (BUILD, PLAN):
        build: argparse.ArgumentParser = commands.add_parser(name)
        build.add_argument("selection", nargs="*")
        build.add_argument("--resources", action="append", default=[])
        build.add_argument("--no-job-settings", action="store_true")
        build.add_argument("--project", type=Path, default=Path("dagnet.toml"))
        build.add_argument("--target", required=True)
        build.add_argument("--no-cache", action="store_true")
        build.add_argument("--params", default="{}")
        build.add_argument("--json", action="store_true")
    publish: argparse.ArgumentParser = commands.add_parser(PUBLISH)
    publish.add_argument("--snapshot")
    publish.add_argument("--project", type=Path, default=Path("dagnet.toml"))
    publish.add_argument("--target")
    server: argparse.ArgumentParser = commands.add_parser(SERVER)
    server.add_argument("--config", type=Path, default=Path("server.toml"))
    location: argparse.ArgumentParser = commands.add_parser(LOCATION)
    location.add_argument("--config", type=Path, default=Path("location.toml"))
    location.add_argument("--target", required=True)
    worker: argparse.ArgumentParser = commands.add_parser(WORKER)
    worker.add_argument("--project", type=Path, default=Path("dagnet.toml"))
    worker.add_argument("--target", required=True)
    worker.add_argument("--idle-shutdown")
    command: argparse.ArgumentParser = commands.add_parser("janitor")
    command.add_argument("--project", type=Path, default=Path("dagnet.toml"))
    target: argparse._MutuallyExclusiveGroup = command.add_mutually_exclusive_group(
        required=True
    )
    target.add_argument("--target")
    target.add_argument("--job")
    command.add_argument("--auto-approve", action="store_true")
    command.add_argument("--scan-store", action="store_true")
    command.add_argument("--json", action="store_true")
