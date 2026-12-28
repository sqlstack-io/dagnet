"""The installed command migrates only the store selected by the server settings."""

import json
import os
import sqlite3
import subprocess
import sys
import time
from contextlib import closing
from datetime import UTC, datetime, timedelta
from pathlib import Path
from urllib.request import urlopen

import pytest

from dagnet._native import PublicationClient
from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


@pytest.mark.skipif(os.name == "nt", reason="SIGTERM drains the Unix listener")
@pytest.mark.parametrize(
    "test_case", [PayloadCase("core", 1)], ids=lambda case: case.description
)
def test_given_a_new_store_when_serving_then_health_answers_and_shutdown_drains(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: PayloadCase
) -> None:
    store: Path = tmp_path / "control.sqlite3"
    monkeypatch.setenv("DAGNET_CONTROL_DATABASE_URL", str(store))
    monkeypatch.delenv("DAGNET_CONTROL_DATABASE_URL_FILE", raising=False)
    (tmp_path / "dagnet_project.toml").write_text("broken [")
    config: Path = tmp_path / "server.toml"
    config.write_text(
        f'[targets.dev]\nartifact_store = "{(tmp_path / "bundles").as_uri()}"\n'
    )
    dgn: str = str(Path(sys.executable).with_name("dgn"))
    log: Path = tmp_path / "server.log"
    with log.open("w") as output:
        server: subprocess.Popen[bytes] = subprocess.Popen(
            [dgn, "server", "--port", "0", "--config", str(config)],
            cwd=tmp_path,
            stderr=output,
        )
        try:
            deadline: float = time.monotonic() + 15
            while "Control API ready: " not in (messages := log.read_text()):
                assert server.poll() is None and time.monotonic() < deadline, messages
                time.sleep(0.05)
            address: str = messages.split("Control API ready: ", 1)[1].splitlines()[0]
            assert address.startswith("127.0.0.1:")
            location: str = json.loads(
                subprocess.check_output(
                    [dgn, "admin", "create-location", "orders", "--json"], cwd=tmp_path
                )
            )["location_id"]
            expiry: str = (datetime.now(UTC) + timedelta(hours=1)).isoformat()
            bearer: str = json.loads(
                subprocess.check_output(
                    [
                        dgn,
                        "admin",
                        "issue-location-token",
                        location,
                        "--expires-at",
                        expiry,
                        "--json",
                    ],
                    cwd=tmp_path,
                )
            )["bearer"]
            client: PublicationClient = PublicationClient(
                f"http://{address}", bearer, location, "dev"
            )
            assert json.loads(client.request(["uploads"])) is True
            other: PublicationClient = PublicationClient(
                f"http://{address}", bearer, location, "orders"
            )
            assert json.loads(other.request(["uploads"])) is False
            with pytest.raises(
                ValueError, match=r"artifact_store under \[targets.orders\]"
            ):
                other.request(["pending"])
            assert json.loads(client.request(["pending"])) is None
            with pytest.raises(ValueError, match="403|Publishing default"):
                client.request(["default", "bundles", "a" * 64, "6"])
            with closing(sqlite3.connect(store)) as connection:
                assert connection.execute(
                    "SELECT COUNT(*) FROM dgn_schema_components WHERE component = ?",
                    (test_case.description,),
                ).fetchone() == (test_case.expected_size,)
                connection.execute("BEGIN IMMEDIATE")
                with urlopen(f"http://{address}/livez", timeout=3) as response:
                    assert response.read() == b"ok\n"
                with urlopen(f"http://{address}/api/health", timeout=3) as response:
                    assert response.headers["Cache-Control"] == "no-store"
                    assert json.load(response)["status"] == "healthy"
            server.terminate()
            assert server.wait(timeout=10) == 0, log.read_text()
            assert "Control service stopped successfully" in log.read_text()
        finally:
            server.kill()
            server.wait()


@pytest.mark.parametrize(
    "test_case", [PayloadCase("core", 1)], ids=lambda case: case.description
)
def test_given_a_file_url_when_migrating_then_only_the_selected_store_changes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: PayloadCase
) -> None:
    config: Path = tmp_path / "server.toml"
    config.write_text('[server]\ndatabase_env = "ORDERS_DATABASE"\n')
    store: Path = tmp_path / "orders.sqlite3"
    secret: Path = tmp_path / "store.url"
    secret.write_text(f"{store}\n")
    monkeypatch.setenv("ORDERS_DATABASE_FILE", str(secret))
    monkeypatch.setenv("ORDERS_DATABASE", "do-not-print-this")
    command: list[str] = [
        str(Path(sys.executable).with_name("dgn")),
        "server",
        "--config",
        str(config),
        "migrate",
    ]
    conflict: subprocess.CompletedProcess[str] = subprocess.run(
        command, cwd=tmp_path, capture_output=True, text=True
    )
    assert conflict.returncode == 1
    assert "both ORDERS_DATABASE and ORDERS_DATABASE_FILE" in conflict.stderr
    assert "do-not-print-this" not in conflict.stderr + conflict.stdout
    monkeypatch.delenv("ORDERS_DATABASE")
    plan: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "--dry-run"],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=True,
    )
    assert "would create" in plan.stdout
    assert not store.exists()
    for expected in ["created schema", "nothing to migrate"]:
        result: subprocess.CompletedProcess[str] = subprocess.run(
            command, cwd=tmp_path, capture_output=True, text=True, check=True
        )
        assert expected in result.stdout
        assert "migration completed successfully" in result.stderr
    with closing(sqlite3.connect(store)) as connection:
        assert connection.execute(
            "SELECT COUNT(*) FROM dgn_schema_components WHERE component = ?",
            (test_case.description,),
        ).fetchone() == (test_case.expected_size,)
    assert not (tmp_path / ".dagnet").exists()


@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 1)], ids=lambda case: case.description
)
def test_given_a_local_owner_when_disabling_an_account_then_the_key_is_shown_only_at_creation(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: PayloadCase
) -> None:
    monkeypatch.setenv("DAGNET_CONTROL_DATABASE_URL", str(tmp_path / "control.sqlite3"))
    monkeypatch.delenv("DAGNET_CONTROL_DATABASE_URL_FILE", raising=False)
    command: list[str] = [str(Path(sys.executable).with_name("dgn")), "admin"]
    created: subprocess.CompletedProcess[str] = subprocess.run(
        [
            *command,
            "create-service-account",
            test_case.description,
            "--role",
            "viewer",
            "--json",
        ],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=True,
    )
    key: str = json.loads(created.stdout)["key"]
    assert key.startswith("dgnk_")
    assert key not in created.stderr
    disabled: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "disable-service-account", test_case.description, "--json"],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=True,
    )
    assert key not in disabled.stdout + disabled.stderr
    listing: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "list-service-accounts", "--json"],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=True,
    )
    assert key not in listing.stdout + listing.stderr
    accounts: list[dict] = json.loads(listing.stdout)
    assert len(accounts) == test_case.expected_size
    assert accounts[0]["name"] == test_case.description
    assert accounts[0]["role"] == "viewer"
    assert accounts[0]["disabled_at"] is not None


@pytest.mark.skipif(os.name == "nt", reason="SIGTERM drains the Unix scheduler")
@pytest.mark.parametrize(
    "test_case", [PayloadCase("scheduler", 1)], ids=lambda case: case.description
)
def test_given_a_standalone_scheduler_when_elected_then_no_api_is_bound(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: PayloadCase
) -> None:
    store: Path = tmp_path / "control.sqlite3"
    monkeypatch.setenv("DAGNET_CONTROL_DATABASE_URL", str(store))
    monkeypatch.delenv("DAGNET_CONTROL_DATABASE_URL_FILE", raising=False)
    dgn: str = str(Path(sys.executable).with_name("dgn"))
    subprocess.run([dgn, "server", "migrate"], cwd=tmp_path, check=True)
    log: Path = tmp_path / "scheduler.log"
    with log.open("w") as output, closing(sqlite3.connect(store)) as connection:
        process: subprocess.Popen[bytes] = subprocess.Popen(
            [dgn, test_case.description], cwd=tmp_path, stderr=output
        )
        try:
            deadline: float = time.monotonic() + 15
            while not connection.execute(
                "SELECT epoch FROM dgn_scheduler_lease WHERE name=? AND epoch=?",
                (test_case.description, test_case.expected_size),
            ).fetchone():
                assert process.poll() is None and time.monotonic() < deadline, (
                    log.read_text()
                )
                time.sleep(0.05)
            process.terminate()
            assert process.wait(timeout=10) == 0, log.read_text()
            assert "Control API listening" not in log.read_text()
        finally:
            process.kill()
            process.wait()
