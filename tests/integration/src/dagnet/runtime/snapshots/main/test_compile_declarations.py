"""Compile a project's jobs, schedules and sensors: each is sent with its source, and jobs and schedules say where they are declared."""

import sys
from pathlib import Path

import pytest

from dagnet.cli.main._compile_snapshot import compile_snapshot
from tests.integration.src.dagnet.runtime.snapshots.main._test_types import (
    DeclarationsCase,
)

JOB: str = 'name = "daily_job"\ndescription = "Build orders."\nselect = "orders"\nschedule = { cron = "0 6 * * *", timezone = "UTC" }\n'
SENSOR: str = '@sensor(description="Look for new orders.")\ndef watch_orders(ctx):\n    return SkipReason("none")\n'


@pytest.mark.parametrize(
    "test_case",
    [
        DeclarationsCase("a sensor at the top of its file", sensor_preamble="", expected_sensor_line=2),
        DeclarationsCase(
            "a sensor after a helper", sensor_preamble="\n\ndef helper():\n    return 1\n\n", expected_sensor_line=7
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_a_job_schedule_and_sensor_when_compiled_then_each_source_is_sent_with_its_line(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: DeclarationsCase
) -> None:
    (tmp_path / "dagnet_project.toml").write_text(
        'default_target = "local"\n\n[targets.local]\nartifact_store = "file://.dagnet/orders"\n'
    )
    (tmp_path / "python" / "nodes").mkdir(parents=True)
    (tmp_path / "python" / "nodes" / "orders.py").write_text(
        "from dagnet.assets import asset\n\n\n@asset()\ndef orders(ctx):\n    return 1\n"
    )
    (tmp_path / "orchestration" / "jobs").mkdir(parents=True)
    (tmp_path / "orchestration" / "jobs" / "daily_job.toml").write_text(JOB)
    (tmp_path / "orchestration" / "watch.py").write_text(
        "from dagnet.orchestration import SkipReason, sensor\n" + test_case.sensor_preamble + SENSOR
    )
    monkeypatch.chdir(tmp_path)
    # A compile runs in a fresh project interpreter; here each case must not reuse the last one's modules.
    for name in ["python", "python.nodes", "python.nodes.orders", "orchestration", "orchestration.watch"]:
        monkeypatch.delitem(sys.modules, name, raising=False)

    document: dict = compile_snapshot(name="default", target="local")

    job: dict = {"source_file": "orchestration/jobs/daily_job.toml", "line": 1, "code": JOB}
    declared_at: dict = {"path": "orchestration/jobs/daily_job.toml", "line": 1}
    assert document["declarations"] == {
        "jobs": {"daily_job": job},
        "triggers": {
            "daily_job": job,
            "watch_orders": {
                "source_file": "orchestration/watch.py",
                "line": test_case.expected_sensor_line,
                "code": SENSOR,
            },
        },
    }, test_case.description
    assert document["jobs"]["daily_job"]["declared_at"] == declared_at, test_case.description
    assert document["schedules"]["daily_job"]["declared_at"] == declared_at, test_case.description
