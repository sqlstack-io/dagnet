"""Bind the worker before importing any user code."""

import runpy
import sys
from pathlib import Path

import psutil
from pydantic import TypeAdapter

from dagnet._native import LocalWorker
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.engine.main.execute_asset import execute_asset
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.models import AssetDefinition
from dagnet.resources.exceptions import ResourceError
from dagnet.resources.models import AssetTask


def run_task() -> None:
    if sys.argv[2]:
        (Path(sys.argv[2]) / "cgroup.procs").write_text("0")
    payload: Path = Path(sys.argv[1])
    task: AssetTask = TypeAdapter(AssetTask).validate_json(payload.read_bytes())
    _bind(task)
    for function in runpy.run_path(str(task.project)).values():
        if not callable(function):
            continue
        definition: AssetDefinition | None = read_asset_definition(function)
        if definition is not None and definition.name == task.version.asset:
            _ = execute_asset(
                store=BlobStore(uri=task.uri, cache=task.cache, database=task.database),
                function=function,
                inputs=task.inputs,
                version=task.version,
                parameters=task.parameters,
                key=task.key,
                resources=task.resources,
            )
            payload.with_suffix(".done").touch()
            return
    raise ResourceError(f"Missing asset: {task.version.asset}")


def _bind(task: AssetTask) -> None:
    if psutil.WINDOWS:
        LocalWorker.limit_task(task.resources.memory_bytes())
    process: psutil.Process = psutil.Process()
    if hasattr(process, "cpu_affinity"):
        process.cpu_affinity(process.cpu_affinity()[: task.resources.cpu or 1])
    if psutil.LINUX:
        priority: Path = Path("/proc/self/oom_score_adj")
        priority.write_text(str(max(900, int(priority.read_text()))))
