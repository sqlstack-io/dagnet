"""Drain a pool over an outbound connection, keeping credentials out of task environments."""

import os
import re
import sys
import tomllib
from pathlib import Path

from filelock import FileLock

from dagnet._native import RemoteWorker
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.resources.classes.worker_session import WorkerSession
from dagnet.resources.exceptions import ResourceError
from dagnet.resources.models import WorkerSettings


def run_worker(*, project: Path, target: str, idle_shutdown: str | None) -> None:
    with project.with_name("worker.toml").open("rb") as stream:
        config: WorkerSettings = WorkerSettings.model_validate(
            tomllib.load(stream).get("worker", {})
        )
    duration: str = config.idle_shutdown if idle_shutdown is None else idle_shutdown
    if not re.fullmatch(r"[0-9]+[smh]", duration):
        raise ResourceError("Expected an idle duration such as 30s, 10m or 1h")
    seconds: int = int(duration[:-1]) * {"s": 1, "m": 60, "h": 3600}[duration[-1]]
    store: BlobStore = open_artifact_store(project=project, target=target)
    print(f"Connecting worker to pool {config.pool}...", file=sys.stderr)
    with FileLock(store.index.database.with_suffix(".worker.lock"), timeout=0):
        client: RemoteWorker = RemoteWorker(
            config.server, os.environ.pop(config.token_env, ""), str(config.identity)
        )
        session: WorkerSession = WorkerSession(
            project=project, store=store, client=client, config=config
        )
        session.drain(seconds)
    print("Worker idle and deregistered.", file=sys.stderr)
