"""Exercise the CLI handoff behind a trusted loopback proxy, without browser cookies."""

import json
import socket
import sqlite3
import subprocess
import sys
import time
from contextlib import closing
from datetime import UTC, datetime, timedelta
from pathlib import Path
from urllib.request import Request, urlopen

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


@pytest.mark.skipif(sys.platform != "linux", reason="isolated Linux credential file")
@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 15)], ids=lambda case: case.description
)
def test_given_a_proxy_when_the_browser_approves_then_only_a_live_session_refreshes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: PayloadCase
) -> None:
    database: Path = tmp_path / "control.sqlite3"
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.setenv("DAGNET_CONTROL_DATABASE_URL", str(database))
    monkeypatch.delenv("DAGNET_CONTROL_SERVER", raising=False)
    monkeypatch.delenv("DBUS_SESSION_BUS_ADDRESS", raising=False)
    monkeypatch.delenv("XDG_RUNTIME_DIR", raising=False)
    dgn: Path = Path(sys.executable).with_name("dgn")
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port: int = listener.getsockname()[1]
    origin = f"http://127.0.0.1:{port}"
    config: Path = tmp_path / "server.toml"
    config.write_text(
        f'[server]\nport = {port}\nallow_http_login = true\nscheduler = false\n[trusted_proxy]\norigin = "{origin}"\n'
    )
    (tmp_path / "dagnet_project.toml").write_text(
        f'default_target = "dev"\n[targets.dev.control]\nserver = "{origin}"\nallow_http_login = true\n'
    )
    log: Path = tmp_path / "server.log"
    progress: Path = tmp_path / "login.log"
    with log.open("w") as output, progress.open("w") as messages:
        server: subprocess.Popen[bytes] = subprocess.Popen(
            [dgn, "server", "--config", config], cwd=tmp_path, stderr=output
        )
        try:
            deadline: float = time.monotonic() + 15
            while "Control API ready" not in log.read_text():
                assert server.poll() is None and time.monotonic() < deadline, (
                    log.read_text()
                )
                time.sleep(0.05)
            login: subprocess.Popen[bytes] = subprocess.Popen(
                [dgn, "login", "--no-browser"], cwd=tmp_path, stderr=messages
            )
            try:
                while "Verification code:" not in (text := progress.read_text()):
                    assert login.poll() is None and time.monotonic() < deadline, text
                    time.sleep(0.05)
                code: str = text.split(f"{origin}/auth/cli#")[1].split()[0]
                approval: Request = Request(
                    f"{origin}/api/auth/cli/approve",
                    data=json.dumps({"browser_code": code, "approve": True}).encode(),
                    headers={
                        "Origin": origin,
                        "X-Dgn-User": test_case.description,
                        "Content-Type": "application/json",
                    },
                )
                with urlopen(approval, timeout=5) as response:
                    assert response.status == 204
                assert login.wait(timeout=10) == 0, progress.read_text()
            finally:
                login.kill()
                login.wait()
            status: list = [dgn, "login", "status"]
            with closing(sqlite3.connect(database)) as connection:
                assert connection.execute(
                    "SELECT cli_idle_minutes FROM dgn_sessions"
                ).fetchall() == [(test_case.expected_size,)]
                now: datetime = datetime.now(UTC)
                connection.execute(
                    "UPDATE dgn_sessions SET expires_at=?",
                    ((now + timedelta(seconds=30)).isoformat(),),
                )
                connection.commit()
                identity: dict = json.loads(
                    subprocess.check_output(status, cwd=tmp_path, timeout=5)
                )
                assert datetime.fromisoformat(
                    identity["expires_at"]
                ) >= now + timedelta(minutes=test_case.expected_size - 1)
                connection.execute(
                    "UPDATE dgn_sessions SET expires_at=?",
                    ((now - timedelta(minutes=1)).isoformat(),),
                )
                connection.commit()
                assert subprocess.run(status, cwd=tmp_path, timeout=5).returncode == 1
                assert (
                    datetime.fromisoformat(
                        connection.execute(
                            "SELECT expires_at FROM dgn_sessions"
                        ).fetchone()[0]
                    )
                    < now
                )
        finally:
            server.terminate()
            server.wait(timeout=10)
