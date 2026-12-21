"""Run a sized asset in a fresh process. The parent owns the memory watchdog."""

import os
import signal
import subprocess
import sys
import time
from contextlib import suppress
from pathlib import Path
from tempfile import TemporaryDirectory

import psutil
from pydantic import TypeAdapter

from dagnet._native import LocalWorker
from dagnet.artifacts.models import ArtifactVersion
from dagnet.resources._helpers.cgroup import task_group
from dagnet.resources.classes.local_pool import LocalPool
from dagnet.resources.constants import RENEW_SECONDS
from dagnet.resources.exceptions import ResourceError
from dagnet.resources.models import AssetTask


def launch_task(*, task: AssetTask, pool: LocalPool) -> ArtifactVersion:
    cores: str = str(task.resources.cpu or 1)
    env: dict[str, str] = dict(
        os.environ,
        OMP_NUM_THREADS=cores,
        POLARS_MAX_THREADS=cores,
        OPENBLAS_NUM_THREADS=cores,
        MKL_NUM_THREADS=cores,
    )
    with (
        TemporaryDirectory() as root,
        task_group(task.resources) as group,
        pool.lease(task=task, hard=group is not None or psutil.WINDOWS) as (
            worker,
            binding,
            cpus,
        ),
    ):
        env.update(binding)
        payload: Path = Path(root) / "task.json"
        payload.write_bytes(TypeAdapter(AssetTask).dump_json(task))
        with subprocess.Popen(
            [
                sys.executable,
                "-c",
                "from dagnet.resources.main._run_task import run_task; run_task()",
                str(payload),
                str(group) if group else "",
                ",".join(map(str, cpus)),
            ],
            env=env,
            stdout=sys.stderr,
            start_new_session=True,
        ) as child:
            try:
                _watch(child=child, task=task, worker=worker, pool=pool)
            finally:
                _stop_tree(child)
        if child.returncode or not payload.with_suffix(".done").exists():
            raise ResourceError(
                f"{task.version.asset} failed in worker (exit {child.returncode})"
            )
    return task.version


def _stop_tree(child: subprocess.Popen) -> None:
    if psutil.POSIX:
        with suppress(ProcessLookupError):
            os.killpg(child.pid, signal.SIGKILL)
    elif child.poll() is None:
        child.kill()


def _watch(
    *, child: subprocess.Popen, task: AssetTask, worker: LocalWorker, pool: LocalPool
) -> None:
    limit: int = task.resources.memory_bytes()
    renew_at: float = time.monotonic() + RENEW_SECONDS
    while child.poll() is None:
        try:
            child.wait(timeout=0.5)
        except subprocess.TimeoutExpired:
            if pool.cancelled.is_set():
                raise ResourceError(f"Cancelled {task.version.asset}")
            if time.monotonic() >= renew_at:
                worker.renew()
                renew_at = time.monotonic() + RENEW_SECONDS
            if not limit:
                continue
            used: int = 0
            try:
                root: psutil.Process = psutil.Process(child.pid)
                for process in [root, *root.children(recursive=True)]:
                    with suppress(psutil.NoSuchProcess):
                        used += process.memory_info().rss
            except psutil.NoSuchProcess:
                continue
            if used > limit:
                raise ResourceError(
                    f"{task.version.asset} used {used} bytes, leased {limit} bytes"
                )
