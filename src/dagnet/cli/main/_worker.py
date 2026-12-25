"""Replace the supervised process with the pinned project's interpreter."""

import json
import os
import shutil
import sys
from pathlib import Path
from uuid import UUID

from dagnet._native import dispatch_cli_arguments
from dagnet.cli._helpers.run_outcomes import reported_step
from dagnet.cli.constants import UPSTREAM_OUTCOMES
from dagnet.snapshots.main.bundle_store import bundle_store
from dagnet.snapshots.main.prepare_generation import prepare_generation


def dispatch_command() -> tuple[dict, int | None]:
    request: str | None = os.environ.pop("DAGNET_WORKER_REQUEST", None)
    if request is None:
        return dispatch_cli_arguments(
            sys.argv[1:], shutil.get_terminal_size().columns, sys.stderr.isatty()
        )
    payload: dict = json.loads(request)
    run: dict = payload["run"]
    cache: Path = Path.cwd() / ".dagnet"
    cache.mkdir(exist_ok=True)
    # The supervisor reads this process's stdout as the run's report, and the project's interpreter writes on after it.
    with os.fdopen(os.dup(1), "w", encoding="utf-8") as report:
        with reported_step(report, "fetched"):
            store, bundle = bundle_store(source=payload["source"], cache=cache)
        with reported_step(report, "prepared_environment"):
            project, interpreter, _ = prepare_generation(
                store=store,
                location=UUID(run["location_id"]),
                snapshot=UUID(run["snapshot_id"]),
                bundle=bundle,
            )
    os.chdir(project)
    os.execv(
        interpreter,
        [
            str(interpreter),
            "-I",
            "-B",
            "-c",
            "import sys,json; sys.path.append(sys.argv.pop(1)); "
            "from dagnet.cli.main.dgn import dgn; "
            "sys.exit(dgn(claim=json.loads(sys.argv.pop(1))))",
            str(Path(__file__).resolve().parents[3]),
            json.dumps({**run, UPSTREAM_OUTCOMES: payload.get("upstream", [])}),
            *sys.argv[1:],
        ],
    )
