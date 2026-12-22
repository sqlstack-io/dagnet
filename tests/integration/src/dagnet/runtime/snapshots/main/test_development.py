"""Exercise the installed local session, including the real signal handler."""

import os
import shutil
import socket
import sqlite3
import subprocess
import sys
import time
from contextlib import closing
from http.client import HTTPConnection
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.snapshots.main._test_types import (
    DevelopmentCase,
    PollCase,
    DeliveryCase,
)


@pytest.mark.parametrize(
    "test_case",
    [
        DevelopmentCase("default", (), "paused"),
        DevelopmentCase("explicit activation", ("--triggers",), "running"),
        DevelopmentCase("no scheduler", ("--no-scheduler",), "paused"),
    ],
    ids=lambda case: case.description,
)
def test_given_a_project_when_dev_starts_then_it_publishes_and_stops(
    tmp_path: Path, test_case: DevelopmentCase
) -> None:
    project: Path = shutil.copytree(
        "crates/dagnet-cli/tests/dispatch/orders", tmp_path / "orders"
    )
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port: int = listener.getsockname()[1]
    database: Path = project / ".dagnet/control.sqlite3"
    log: Path = tmp_path / "dev.log"
    with log.open("w") as output:
        dev: subprocess.Popen = subprocess.Popen(
            [
                Path(sys.executable).with_name("dgn"),
                "dev",
                "--port",
                str(port),
                *test_case.options,
            ],
            cwd=project,
            env={**os.environ, "ORDER_COUNT": "17"},
            stdout=output,
            stderr=subprocess.STDOUT,
        )
        try:
            deadline: float = time.monotonic() + 20
            while "ready  http://" not in log.read_text():
                assert dev.poll() is None and time.monotonic() < deadline, (
                    log.read_text()
                )
                time.sleep(0.05)
            with closing(sqlite3.connect(database)) as db:
                assert db.execute(
                    "SELECT status FROM dgn_trigger_state"
                ).fetchone() == (test_case.expected_status,)
            with closing(HTTPConnection("127.0.0.1", port, timeout=3)) as client:
                client.request("GET", "/livez")
                assert client.getresponse().status == 200
            with closing(HTTPConnection("127.0.0.1", port, timeout=3)) as client:
                client.request(
                    "GET", "/api/openapi.json", headers={"Host": "unknown.example.com"}
                )
                assert client.getresponse().status == 403
        finally:
            dev.terminate()
            dev.wait(timeout=5)
    assert dev.returncode == 143, log.read_text()
    assert "dgn dev stopped" in log.read_text()


@pytest.mark.parametrize(
    "test_case",
    [
        PollCase("missing key", "None", "needs a run_key"),
        PollCase("blank key", "' '", "needs a run_key"),
    ],
    ids=lambda case: case.description,
)
def test_given_a_published_poll_when_tried_then_providers_run_without_a_tick(
    tmp_path: Path,
    test_case: PollCase,
) -> None:
    project: Path = shutil.copytree(
        "crates/dagnet-cli/tests/dispatch/orders", tmp_path / "orders"
    )
    script: Path = project / "orchestration/orders.py"
    script.write_text("""from dagnet.orchestration import sensor, RunRequest
@sensor(description="Read the order count.")
def count_orders(ctx, order_source):
    assert ctx.event is None and ctx.target == "local"
    return RunRequest(job="orders_job",run_key=str(order_source.order_count))
""")
    executable: Path = Path(sys.executable).with_name("dgn")
    log: Path = tmp_path / "dev.log"
    with log.open("w") as output:
        dev: subprocess.Popen = subprocess.Popen(
            [executable, "dev", "--port", "0", "--no-scheduler"],
            cwd=project,
            stdout=output,
            stderr=subprocess.STDOUT,
        )
        try:
            deadline: float = time.monotonic() + 20
            while "ready  http://" not in log.read_text():
                assert dev.poll() is None and time.monotonic() < deadline, (
                    log.read_text()
                )
                time.sleep(0.05)
        finally:
            dev.terminate()
            dev.wait(timeout=5)
    trial: list = [executable, "sensor", "try", "count_orders"]
    assert "polls instead" in subprocess.check_output(trial, cwd=project, text=True)
    assert "orders_job  (run key 23)" in subprocess.check_output(
        [*trial, "--latest"],
        cwd=project,
        text=True,
        env={**os.environ, "ORDER_COUNT": "23"},
    )
    script.write_text(
        script.read_text().replace(
            "run_key=str(order_source.order_count)", f"run_key={test_case.key}"
        )
    )
    failed: subprocess.CompletedProcess = subprocess.run(
        [*trial, "--latest"],
        cwd=project,
        text=True,
        capture_output=True,
        env={**os.environ, "ORDER_COUNT": "23"},
    )
    assert failed.returncode == 1
    assert test_case.expected_error in failed.stdout
    with closing(sqlite3.connect(project / ".dagnet/control.sqlite3")) as db:
        assert db.execute(
            "SELECT COUNT(*) FROM dgn_sensor_evaluation_events"
        ).fetchone() == (0,)
        assert db.execute("SELECT COUNT(*) FROM dgn_runs").fetchone() == (0,)


@pytest.mark.parametrize(
    "test_case",
    [
        DeliveryCase("failed check", "FAILED", "failed", "19", ("check:counted",)),
        DeliveryCase("on success", "SUCCESS", "success", "17", ()),
        DeliveryCase("any terminal outcome", "COMPLETED", "success", "17", ()),
    ],
    ids=lambda case: case.description,
)
def test_given_repeated_polls_when_the_job_completes_then_one_run_delivers_one_event(
    tmp_path: Path, test_case: DeliveryCase
) -> None:
    project: Path = shutil.copytree(
        "crates/dagnet-cli/tests/dispatch/orders", tmp_path / "orders"
    )
    job: Path = project / "orchestration/jobs/orders_job.toml"
    job.write_text(job.read_text().split("schedule =")[0])
    (
        project / "orchestration/watch.py"
    ).write_text(f"""from dagnet.orchestration import sensor, RunRequest, SkipReason, run_event, RunEventKind
@sensor(description="Verify orders", minimum_interval_seconds=2)
def count_orders(ctx, order_source):
    ctx.cursor = str(order_source.order_count)
    return RunRequest(job="orders_job",run_key="today")
@sensor(description="Read outcome",minimum_interval_seconds=2,when=run_event(job="orders_job",executed_successfully=["asset:orders"],kinds=[RunEventKind.{test_case.kind}]))
def watch(ctx):
    assert tuple(ctx.event.failed_checks) == {test_case.failed_checks!r}
    assert not ctx.event.failed_nodes
    return SkipReason(ctx.event.job)
""")
    executable: Path = Path(sys.executable).with_name("dgn")
    log: Path = tmp_path / "dev.log"
    with log.open("w") as output:
        dev: subprocess.Popen = subprocess.Popen(
            [executable, "dev", "--port", "0", "--triggers"],
            cwd=project,
            env={**os.environ, "ORDER_COUNT": test_case.count},
            stdout=output,
            stderr=subprocess.STDOUT,
        )
        try:
            deadline: float = time.monotonic() + 20
            while "ready  http://" not in log.read_text():
                assert dev.poll() is None and time.monotonic() < deadline, (
                    log.read_text()
                )
                time.sleep(0.05)
            with closing(sqlite3.connect(project / ".dagnet/control.sqlite3")) as db:
                while (
                    db.execute(
                        "SELECT COUNT(*) FROM dgn_sensor_evaluation_events WHERE phase='completed' AND json_extract(fact_json,'$.request.sensor')='count_orders'"
                    ).fetchone()[0]
                    < 2
                    or not db.execute(
                        "SELECT 1 FROM dgn_sensor_evaluation_events WHERE phase='completed' AND subject_event_id IS NOT NULL"
                    ).fetchone()
                ):
                    assert dev.poll() is None and time.monotonic() < deadline, (
                        log.read_text()
                    )
                    time.sleep(0.1)
                assert db.execute("SELECT origin,status FROM dgn_runs").fetchall() == [
                    ("sensor", test_case.expected_status)
                ]
                run_id: str = db.execute("SELECT run_id FROM dgn_runs").fetchone()[0]
                assert db.execute(
                    "SELECT subject_event_id FROM dgn_sensor_evaluation_events WHERE phase='completed' AND subject_event_id IS NOT NULL"
                ).fetchall() == [(f"run:{run_id}",)]
        finally:
            dev.terminate()
            dev.wait(timeout=5)
    trial: list = [executable, "sensor", "try", "watch"]
    assert f"run:{run_id}" in subprocess.check_output(trial, cwd=project, text=True)
    assert "Skipped: orders_job" in subprocess.check_output(
        [*trial, "--run", run_id], cwd=project, text=True
    )
    assert "Skipped: orders_job" in subprocess.check_output(
        [*trial, "--event", f"run:{run_id}"], cwd=project, text=True
    )
