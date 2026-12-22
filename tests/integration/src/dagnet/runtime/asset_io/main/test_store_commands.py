"""The installed command migrates only the store selected by the server settings."""

import json
import sqlite3
import subprocess
import sys
from contextlib import closing
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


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
