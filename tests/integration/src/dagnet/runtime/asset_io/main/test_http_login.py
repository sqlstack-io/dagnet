"""Exercise the CLI handoff behind a trusted loopback proxy, without browser cookies."""

import hashlib
import json
import os
import shutil
import socket
import sqlite3
import subprocess
import sys
import time
from contextlib import closing
from datetime import UTC, datetime, timedelta
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import (
    API_KEY_ENV,
    PayloadCase,
)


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
    monkeypatch.delenv(API_KEY_ENV, raising=False)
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
        f'[targets.local]\nartifact_store = "{tmp_path.as_uri()}"\nallow_named_snapshots = true\n'
    )
    (tmp_path / "dagnet_project.toml").write_text(
        f'default_target = "dev"\n[targets.dev.control]\nallow_http_login = true\n[control]\nserver = "{origin}"\n'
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
            checkout: Path = shutil.copytree(
                "crates/dagnet-cli/tests/dispatch/orders", tmp_path / "orders"
            )
            with (checkout / "dagnet_project.toml").open("a") as project:
                project.write(
                    f'\n[targets.local.control]\nallow_http_login = true\n[control]\nserver = "{origin}"\n'
                )
            location: str = json.loads(
                subprocess.check_output(
                    [dgn, "admin", "create-location", "orders", "--json"], cwd=checkout
                )
            )["location_id"]
            with (checkout / "dagnet_project.toml").open("a") as project:
                project.write('location = "orders"\n')
            token: str = json.loads(
                subprocess.check_output(
                    [
                        dgn,
                        "admin",
                        "issue-location-token",
                        location,
                        "--expires-at",
                        (datetime.now(UTC) + timedelta(hours=1)).isoformat(),
                        "--json",
                    ],
                    cwd=checkout,
                )
            )["bearer"]
            scope: list[str] = [
                "--location-id",
                location,
                "--target",
                "local",
                "--server",
                origin,
            ]
            run_process: subprocess.Popen[bytes] = subprocess.Popen(
                [dgn, "location-worker", "serve", *scope],
                cwd=tmp_path,
                env={**os.environ, "DAGNET_LOCATION_TOKEN": token},
            )
            try:
                publish: list = [dgn, "publish", "--snapshot"]
                (checkout / "roles.toml").write_text(
                    '[roles.publishers]\ndescription="Publish orders"\n'
                    '[[roles.publishers.grants]]\nnodes=["tag:daily"]\npermissions=["snapshot.publish"]\n'
                )
                other: Path = tmp_path / "inventory"
                other.mkdir()
                (other / "dagnet_project.toml").write_text(
                    'default_target = "dev"\n[control]\n'
                    'server = "http://127.0.0.1:1"\nlocation = "inventory"\n'
                )
                named: subprocess.CompletedProcess[str] = subprocess.run(
                    [dgn, "--project-dir", "../orders", *publish[1:], "review"],
                    cwd=other,
                    capture_output=True,
                    text=True,
                    timeout=20,
                )
                assert named.returncode == 0, named.stderr
                assert "Published snapshot review, generation 1" in named.stdout
                assert "plain HTTP" in named.stderr
                with closing(sqlite3.connect(database)) as connection:
                    assert (
                        connection.execute(
                            "SELECT role_key FROM dgn_effective_roles"
                        ).fetchall()
                        == []
                    )
                    for approve, granting_role, generation in (
                        (False, "admin", 0),
                        (True, "admin", 1),
                        (True, "publishers", 2),
                    ):
                        with (tmp_path / "publish.log").open("w") as report:
                            command: subprocess.Popen[bytes] = subprocess.Popen(
                                [*publish, "default", "--no-browser"],
                                cwd=checkout,
                                stdout=subprocess.PIPE,
                                stderr=report,
                                env={**os.environ, "SSH_TTY": "yes"},
                            )
                            try:
                                deadline = time.monotonic() + 10
                                while "Verification code:" not in (
                                    text := (tmp_path / "publish.log").read_text()
                                ):
                                    assert (
                                        command.poll() is None
                                        and time.monotonic() < deadline
                                    ), text
                                    time.sleep(0.05)
                                code = text.split("#publish:")[1].split()[0]
                                decision: Request = Request(
                                    f"{origin}/api/auth/cli/publication/decision",
                                    headers={
                                        "Origin": origin,
                                        "X-Dgn-User": test_case.description,
                                        "Content-Type": "application/json",
                                    },
                                    data=json.dumps([code, approve]).encode(),
                                )
                                for role in ("operator", "developer"):
                                    connection.execute(
                                        "UPDATE dgn_role_assignments SET role_key=? WHERE principal_id IN (SELECT principal_id FROM dgn_sessions)",
                                        (role,),
                                    )
                                    connection.commit()
                                    with pytest.raises(HTTPError) as denied:
                                        urlopen(decision, timeout=5)
                                    assert denied.value.code == 403, denied.value.read()
                                connection.execute(
                                    "UPDATE dgn_role_assignments SET role_key=?, location_id=?, target='local' WHERE principal_id IN (SELECT principal_id FROM dgn_sessions)",
                                    (granting_role, location),
                                )
                                connection.commit()
                                with urlopen(decision, timeout=5) as accepted:
                                    assert accepted.status == 204
                                with pytest.raises(HTTPError) as replay:
                                    urlopen(decision, timeout=5)
                                assert replay.value.code == 410
                                result: bytes = command.communicate(timeout=20)[0]
                                assert command.returncode == int(not approve), (
                                    tmp_path / "publish.log"
                                ).read_text()
                                assert (
                                    f"Published snapshot default, generation {generation}".encode()
                                    in result
                                ) == approve
                            finally:
                                command.kill()
                                command.wait()
            finally:
                run_process.terminate()
                run_process.wait(timeout=10)
            status: list = [dgn, "login", "status"]
            with closing(sqlite3.connect(database)) as connection:
                first, second = connection.execute(
                    "SELECT snapshot_id FROM dgn_publications WHERE name='default' ORDER BY generation"
                ).fetchall()
                now: datetime = datetime.now(UTC)
                expired: str = (now - timedelta(minutes=6)).isoformat()
                connection.execute(
                    "UPDATE dgn_publication_approvals SET expires_at=?,client_hash=? WHERE snapshot_id=?",
                    (expired, hashlib.sha256(b"orders-result").hexdigest(), first[0]),
                )
                connection.commit()
                base: str = f"{origin}/api/v1/locations/{location}/targets/local/snapshots/default/requests"
                headers: dict = {"Authorization": "Publication orders-result"}
                receipt: Request = Request(f"{base}/{first[0]}", headers=headers)
                with urlopen(receipt, timeout=5) as response:
                    assert json.load(response)["generation"] == 1
                with pytest.raises(HTTPError) as mismatch:
                    urlopen(Request(f"{base}/{second[0]}", headers=headers), timeout=5)
                assert mismatch.value.code == 400
                connection.execute(
                    "UPDATE dgn_publications SET completed_at=? WHERE snapshot_id=?",
                    (expired, first[0]),
                )
                connection.commit()
                with pytest.raises(HTTPError) as stale:
                    urlopen(receipt, timeout=5)
                assert stale.value.code == 403
                assert connection.execute(
                    "SELECT cli_idle_minutes FROM dgn_sessions"
                ).fetchall() == [(test_case.expected_size,)]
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
                # No location is listening. Each status poll must renew a live session,
                # but the same connected command must stop once authority expires.
                waiting: subprocess.Popen[bytes] = subprocess.Popen(
                    [*publish, "waiting"], cwd=checkout, stderr=subprocess.PIPE
                )
                try:
                    deadline = time.monotonic() + 10
                    while not connection.execute(
                        "SELECT 1 FROM dgn_publications WHERE name='waiting'"
                    ).fetchone():
                        assert waiting.poll() is None and time.monotonic() < deadline
                        time.sleep(0.05)
                    connection.execute(
                        "UPDATE dgn_sessions SET expires_at=?",
                        ((now + timedelta(seconds=30)).isoformat(),),
                    )
                    connection.commit()
                    while datetime.fromisoformat(
                        connection.execute(
                            "SELECT expires_at FROM dgn_sessions"
                        ).fetchone()[0]
                    ) < now + timedelta(minutes=test_case.expected_size - 1):
                        assert waiting.poll() is None and time.monotonic() < deadline
                        time.sleep(0.05)
                    connection.execute(
                        "UPDATE dgn_sessions SET expires_at=?",
                        ((now - timedelta(minutes=1)).isoformat(),),
                    )
                    connection.commit()
                    error: bytes = waiting.communicate(timeout=5)[1]
                    assert waiting.returncode == 1, error
                finally:
                    waiting.kill()
                    waiting.wait()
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
