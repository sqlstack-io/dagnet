"""Call a sensor from its pinned project without inheriting control credentials."""

import json
from pathlib import Path
from dagnet._native import redact_diagnostic_text
import os
import subprocess
from uuid import UUID
from dagnet.snapshots.main.bundle_store import bundle_store
from dagnet.snapshots.main.prepare_generation import prepare_generation


def evaluate_pinned(*, work: dict, cache: Path) -> dict:
    evaluation: dict = work["evaluation"]
    try:
        store, bundle = bundle_store(source=work["source"], cache=cache)
        project, interpreter, _ = prepare_generation(
            store=store,
            location=UUID(evaluation["location_id"]),
            snapshot=UUID(evaluation["snapshot_id"]),
            bundle=bundle,
        )
        env: dict[str, str] = os.environ.copy()
        for key in (
            "DAGNET_CONTROL_DATABASE_URL",
            "DAGNET_LOCATION_TOKEN",
            "DAGNET_API_KEY",
            "PYTHONPATH",
            "PYTHONHOME",
        ):
            env.pop(key, None)
            env.pop(f"{key}_FILE", None)
        response: subprocess.CompletedProcess = subprocess.run(
            [
                str(interpreter),
                "-I",
                "-B",
                "-c",
                "import sys;sys.path.append(sys.argv[1]);from dagnet.cli.main._sensor import evaluate_sensor;evaluate_sensor()",
                str(Path(__file__).resolve().parents[3]),
            ],
            cwd=project,
            env=env,
            input=json.dumps(evaluation),
            capture_output=True,
            text=True,
            timeout=evaluation["definition"]["timeout_seconds"],
            check=True,
        )
        return json.loads(response.stdout)
    except subprocess.TimeoutExpired:
        return {"status": "timed_out"}
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        return {"status": "failed", "error": redact_diagnostic_text(str(error))}
