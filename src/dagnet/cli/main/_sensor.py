"""Run one callback inside the isolated project interpreter."""

import inspect
import json
import sys
from contextlib import redirect_stdout
from datetime import datetime
from itertools import islice
from pathlib import Path
from types import SimpleNamespace

from dagnet.snapshots.exceptions import SnapshotError
from dagnet._native import redact_diagnostic_text
from dagnet.cli._helpers.discovery import project_imports, project_providers
from dagnet.cli._helpers.load_environment import load_environment
from dagnet.cli._helpers.sensors import sensors
from dagnet.cli.constants import CONTEXT, DAG, MAX_SENSOR_RUN_REQUESTS
from dagnet.cli.main._evaluate_pinned import evaluate_pinned
from dagnet.cli.main._project import configure_project
from dagnet.orchestration_declarations.models.authoring import (
    RunRequest,
    Sensor,
    SkipReason,
)
from dagnet.orchestration_declarations.models.sensor_context import SensorContext
from dagnet.orchestration_declarations.models.sensor_events import (
    CheckEvent,
    NodeEvent,
    PlatformEvent,
    RunEvent,
)
from dagnet.provider.classes.session import ProviderSession
from dagnet.provider.main.session import build_provider_session, provider_session_scope


def evaluate_sensor() -> None:
    request: dict = json.load(sys.stdin)
    if request.get("evaluation") is not None:
        print(json.dumps(evaluate_pinned(work=request, cache=Path.cwd() / ".dagnet")))
        return
    with redirect_stdout(sys.stderr), project_imports(Path.cwd()):
        try:
            result: dict = _invoke(request)
        except Exception as error:
            result = {"status": "failed", "error": redact_diagnostic_text(str(error))}
    print(json.dumps(result, allow_nan=False))


def _invoke(request: dict) -> dict:
    args: SimpleNamespace = configure_project(
        SimpleNamespace(command=DAG, target=request["target"], vars={})
    )
    target: dict = args.config["targets"][args.target]
    _ = load_environment(args=args, target=target)
    root: Path = args.project.parent
    declared: dict[str, Sensor] = {
        item.name: item
        for item in sensors(
            root=root, target=args.target, targets=set(args.config["targets"])
        )
    }
    sensor: Sensor = declared[request["sensor"]]
    data: dict | None = request.get("event")
    event: object | None = None
    if data is not None:
        record: type = {
            "run": RunEvent,
            "node": NodeEvent,
            "check": CheckEvent,
            "platform": PlatformEvent,
        }[data.pop("kind")]
        data["occurred_at"] = datetime.fromisoformat(data["occurred_at"])
        event = record(**data)
    context: SensorContext = SensorContext(
        event=event,
        target=args.target,
        evaluation_id=request["evaluation_id"],
        cursor=request.get("cursor", {}).get("custom"),
    )
    session: ProviderSession = build_provider_session(
        discovered_providers=project_providers(root),
        setup_context=SimpleNamespace(target_config=SimpleNamespace(**target)),
        allow_shared=False,
    )
    with session, provider_session_scope(session):
        arguments: dict = {
            name: context if name == CONTEXT else session.get(name)
            for name in inspect.signature(sensor.function).parameters
        }
        return _outcome(value=sensor.function(**arguments), context=context)


def _outcome(*, value: object, context: SensorContext) -> dict:
    if value is None:
        return {"status": "handled", "cursor": context.cursor}
    if isinstance(value, SkipReason):
        if not value.reason.replace("\0", "").strip():
            raise SnapshotError("SkipReason needs a nonempty reason")
        return {
            "status": "skipped",
            "cursor": context.cursor,
            "reason": redact_diagnostic_text(value.reason),
        }
    requests: list = (
        [value]
        if isinstance(value, RunRequest)
        else list(islice(value, MAX_SENSOR_RUN_REQUESTS + 1))
    )
    if len(requests) > MAX_SENSOR_RUN_REQUESTS:
        raise SnapshotError(
            f"a sensor may start at most {MAX_SENSOR_RUN_REQUESTS} runs per call"
        )
    runs: list[dict] = []
    for item in requests:
        if not isinstance(item, RunRequest) or not item.job.strip():
            raise SnapshotError("Expected a RunRequest with a job")
        key: str | None = item.run_key
        if not key or not key.strip():
            if context.event is None:
                raise SnapshotError("a polling sensor's RunRequest needs a run_key")
            key = f"{context.event.id}:{item.job}"
        runs.append({"job": item.job, "run_key": key})
    return {"status": "requested", "cursor": context.cursor, "runs": runs}
