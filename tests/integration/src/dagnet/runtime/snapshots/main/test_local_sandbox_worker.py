"""A scheduler starts the published job independently of the location service."""

import json
import os
import shutil
import sqlite3
import subprocess
import sys
import time
from contextlib import closing
from datetime import UTC, datetime, timedelta
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.snapshots.main._test_types import SandboxWorkerCase


@pytest.mark.parametrize(
    "test_case",
    [
        SandboxWorkerCase(
            "matching count",
            17,
            "success",
            "SELECT generation FROM dgn_publications WHERE snapshot_id=? AND generation IS NOT NULL",
            1,
        ),
        SandboxWorkerCase(
            "unwritable output store",
            17,
            "success",
            "SELECT generation FROM dgn_publications WHERE snapshot_id=? AND generation IS NOT NULL",
            1,
            existing_files=("runs",),
            expected_incomplete=True,
            expected_streams=(),
        ),
        SandboxWorkerCase(
            "failed check",
            19,
            "failed",
            "SELECT json_extract(cursor_json,'$.custom') FROM dgn_trigger_state WHERE cursor_json IS NOT NULL AND EXISTS (SELECT 1 FROM dgn_sensor_evaluation_events WHERE phase='completed' AND json_extract(fact_json,'$.request.snapshot_id')=? AND json_extract(fact_json,'$.outcome.skip_reason')='Checked orders')",
            "19",
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_a_local_sandbox_worker_when_the_checkout_changes_then_it_runs_the_pinned_job(
    tmp_path: Path, test_case: SandboxWorkerCase
) -> None:
    executable: Path = Path(sys.executable).with_name("dgn")
    project: Path = shutil.copytree(
        "crates/dagnet-cli/tests/dispatch/orders", tmp_path / "orders"
    )
    database: Path = tmp_path / "control.sqlite3"
    env: dict = {
        **os.environ,
        "HOME": str(tmp_path),
        "DAGNET_CONTROL_DATABASE_URL": str(database),
        "ORDER_COUNT": str(test_case.order_count),
    }

    def admin(*args: str) -> dict:
        return json.loads(
            subprocess.check_output(
                [executable, "admin", *args, "--json"], cwd=project, env=env
            )
        )

    location: str = admin("create-location", "orders")["location_id"]
    token: str = admin(
        "issue-location-token",
        location,
        "--expires-at",
        (datetime.now(UTC) + timedelta(hours=1)).isoformat(),
    )["bearer"]
    job: Path = project / "orchestration/jobs/orders_job.toml"
    job.write_text(
        job.read_text().replace(
            "cron =",
            f'starts_at = "{(datetime.now(UTC) - timedelta(minutes=2)).isoformat()}", cron =',
        )
    )
    (project / "python/nodes/credentials.py").write_text(
        'import os\nassert not {"DAGNET_LOCATION_TOKEN", "DAGNET_API_KEY", "DAGNET_CONTROL_DATABASE_URL"}.intersection(os.environ)\n'
    )
    (
        project / "orchestration/watch.py"
    ).write_text("""from dagnet.orchestration import sensor, SkipReason
import os
@sensor(description="Check the published provider.")
def watch_orders(ctx, order_source):
    assert not {"DAGNET_LOCATION_TOKEN", "DAGNET_API_KEY", "DAGNET_CONTROL_DATABASE_URL"}.intersection(os.environ)
    ctx.cursor = str(order_source.order_count)
    return SkipReason("Checked orders")
""")
    with (project / "python/nodes/orders.py").open("a") as module:
        module.write('''
@asset(tags=["daily"])
def returns(ctx):
    """No returns to process."""
    return ctx.skip(reason="empty")
''')
    checkout: Path = shutil.copytree(project, tmp_path / "checkout")
    account: list[str] = [
        "create-service-account",
        "orders-deploy",
        "--role",
        "publisher",
        "--location-id",
        location,
        "--target",
        "local",
    ]
    key: str = admin(*account)["key"]
    ordinary: str = admin(
        "create-service-account", "orders-reader", "--role", "operator"
    )["key"]
    (project / "python/nodes/orders.py").write_text(
        'raise RuntimeError("wrong checkout")'
    )
    (project / "orchestration/watch.py").write_text(
        'raise RuntimeError("wrong checkout")'
    )
    config: Path = tmp_path / "server.toml"
    config.write_text(f'''[targets.local]
artifact_store="{tmp_path.as_uri()}"
[[sandbox_workers.local]]
location="orders"
target="local"
project_dir={json.dumps(str(project))}
executable={json.dumps(str(executable))}
max_task_processes=1
server_url="http://localhost"
''')
    log: Path = tmp_path / "server.log"
    (tmp_path / "output").mkdir()
    for filename in test_case.existing_files:
        (tmp_path / "output" / filename).touch()
    with closing(sqlite3.connect(database)) as db, log.open("w") as output:
        server: subprocess.Popen = subprocess.Popen(
            [executable, "server", "--config", config, "--port", "0"],
            cwd=project,
            env=env,
            stderr=output,
        )
        deadline: float = time.monotonic() + 45
        try:
            while "Control API ready: " not in (messages := log.read_text()):
                assert server.poll() is None and time.monotonic() < deadline, messages
                time.sleep(0.05)
            origin: str = (
                "http://" + messages.split("Control API ready: ")[1].splitlines()[0]
            )
            publisher: subprocess.Popen = subprocess.Popen(
                [
                    executable,
                    "location",
                    "serve",
                    "--location-id",
                    location,
                    "--target",
                    "local",
                    "--server",
                    origin,
                ],
                cwd=project,
                env={**env, "DAGNET_LOCATION_TOKEN": token},
            )
            try:

                def publish(
                    credential: str, name: str, target: str
                ) -> subprocess.CompletedProcess[str]:
                    return subprocess.run(
                        [
                            executable,
                            "publish",
                            "--server",
                            origin,
                            "--location-id",
                            location,
                            "--target",
                            target,
                            "--snapshot",
                            name,
                        ],
                        cwd=checkout,
                        env={**env, "DAGNET_API_KEY": credential},
                        capture_output=True,
                        text=True,
                        timeout=20,
                    )

                for credential, name, target in [
                    (ordinary, "default", "local"),
                    (key, "review", "local"),
                    (key, "default", "other"),
                ]:
                    denied: subprocess.CompletedProcess[str] = publish(
                        credential, name, target
                    )
                    assert denied.returncode != 0 and "HTTP 403" in denied.stderr
                    assert credential not in denied.stderr + denied.stdout
                assert db.execute(
                    "SELECT count(*) FROM dgn_publications"
                ).fetchone() == (0,)
                result: subprocess.CompletedProcess[str] = publish(
                    key, "default", "local"
                )
                assert result.returncode == 0, result.stderr
                assert "Published snapshot default, generation 1" in result.stdout
                snapshot: str = db.execute(
                    "SELECT snapshot_id FROM dgn_publications"
                ).fetchone()[0]
                admin("disable-service-account", "orders-deploy")
                assert publish(key, "default", "local").returncode != 0
                while not (
                    observed := db.execute(test_case.wait_for, (snapshot,)).fetchone()
                ):
                    assert publisher.poll() is None and time.monotonic() < deadline, (
                        log.read_text()
                    )
                    time.sleep(0.05)
                assert observed == (test_case.expected_observation,)
            finally:
                publisher.terminate()
                publisher.wait(timeout=10)
            while not (
                row := db.execute(
                    "SELECT status,worker_instance,run_id FROM dgn_runs WHERE snapshot_id=? AND ended_at IS NOT NULL ORDER BY queued_at LIMIT 1",
                    (snapshot,),
                ).fetchone()
            ):
                assert server.poll() is None and time.monotonic() < deadline, (
                    log.read_text()
                )
                time.sleep(0.1)
            assert row[:2] == (test_case.expected_status, None), log.read_text()
            assert db.execute(
                "SELECT node_key,kind,status FROM dgn_run_nodes WHERE run_id=? AND finished_storage_id IS NOT NULL ORDER BY node_key",
                (row[2],),
            ).fetchall() == [
                ("asset:orders", "node", "success"),
                ("asset:returns", "node", "skipped"),
                ("check:counted", "check", test_case.expected_status),
            ]
            assert f"verified {test_case.order_count} orders" in log.read_text()
            reader: dict[str, str] = {**env, "DAGNET_API_KEY": ordinary}
            scope: list[str] = [
                "--server",
                origin,
                "--location-id",
                location,
                "--target",
                "local",
            ]
            details: dict = json.loads(
                subprocess.check_output(
                    [executable, "runs", "show", row[2], *scope, "--json"],
                    cwd=checkout,
                    env=reader,
                    timeout=15,
                )
            )
            assert details["run"]["status"] == test_case.expected_status
            assert (
                "Run output incomplete" in (details["run"]["status_reason"] or "")
            ) == test_case.expected_incomplete
            assert db.execute(
                "SELECT DISTINCT stream FROM dgn_run_output_segments WHERE run_id=? AND node_key='check:counted'",
                (row[2],),
            ).fetchall() == list(test_case.expected_streams)
            assert len(details["nodes"]) == 3
            assert details["errors"] == []
            assert bool(details.get("errors_withheld")) == (
                test_case.expected_status == "failed"
            )
            denied = subprocess.run(
                [executable, "logs", row[2], *scope],
                cwd=checkout,
                env=reader,
                capture_output=True,
                text=True,
                timeout=15,
            )
            assert denied.returncode != 0 and not denied.stdout
            assert "view.evidence" in denied.stderr
        finally:
            server.terminate()
            server.wait(timeout=15)
        # Age only this finished run. Output expires before the run record.
        db.execute(
            "UPDATE dgn_runs SET ended_at=? WHERE run_id=?",
            ((datetime.now(UTC) - timedelta(days=2)).isoformat(), row[2]),
        )
        db.commit()
        config.write_text("[retention]\nrun_log_days=5\nrun_output_days=1\n")
        scheduler: subprocess.Popen = subprocess.Popen(
            [executable, "scheduler", "--config", config],
            cwd=project,
            env=env,
            stderr=output,
        )
        try:
            deadline = time.monotonic() + 15
            while db.execute(
                "SELECT 1 FROM dgn_run_output WHERE run_id=?", (row[2],)
            ).fetchone():
                assert scheduler.poll() is None and time.monotonic() < deadline, (
                    log.read_text()
                )
                time.sleep(0.05)
            assert not list((tmp_path / "output" / "runs" / row[2]).rglob("*.zst"))
            assert db.execute(
                "SELECT status FROM dgn_runs WHERE run_id=?", (row[2],)
            ).fetchone() == (test_case.expected_status,)
        finally:
            scheduler.terminate()
            scheduler.wait(timeout=15)
