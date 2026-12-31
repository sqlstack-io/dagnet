"""Person commands use the shared client before project discovery."""

import json
import subprocess
import sys
from pathlib import Path
from uuid import uuid4

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import (
    API_KEY_ENV,
    InvalidCase,
    PayloadCase,
    RunReadCase,
)
from tests.integration.src.dagnet.runtime.snapshots.main.helpers import replies


@pytest.mark.parametrize(
    "test_case",
    [
        RunReadCase("runs", (), {"runs": [], "unreadable": []}),
        RunReadCase(
            "logs", (str(uuid4()),), {"rows": [], "line_count": 0, "from": 1, "to": 1}
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_a_local_target_when_reading_runs_then_only_an_explicit_target_overrides_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: RunReadCase
) -> None:
    monkeypatch.setenv(API_KEY_ENV, "example-key")
    (tmp_path / "dagnet_project.toml").write_text(
        'default_target = "dev"\n[targets.dev]\n[targets.orders]\n'
    )
    nested: Path = tmp_path / "reports"
    nested.mkdir()
    command: list[str] = [
        str(Path(sys.executable).with_name("dgn")),
        test_case.description,
        *test_case.arguments,
    ]
    with replies([test_case.page] * len(test_case.expected_targets)) as (server, sent):
        command.extend(
            [
                "--server",
                server.removesuffix("/control"),
                "--location-id",
                str(uuid4()),
                "--json",
            ]
        )
        subprocess.check_output(command, cwd=nested, timeout=10)
        local: Path = tmp_path / "dagnet_local.toml"
        local.write_text('target = "test"\n[targets.test]\n')
        subprocess.check_output(command, cwd=nested, timeout=10)
        local.write_text('target = "stale"\n')
        rejected: subprocess.CompletedProcess[str] = subprocess.run(
            command, cwd=nested, capture_output=True, text=True, timeout=10
        )
        assert rejected.returncode != 0 and "unknown target" in rejected.stderr
        subprocess.check_output(
            [*command, "--target", "orders"], cwd=nested, timeout=10
        )
    assert (
        tuple(url.split("/targets/")[1].split("/")[0] for _, url, _ in sent)
        == test_case.expected_targets
    )


@pytest.mark.parametrize(
    "test_case",
    [
        InvalidCase("publisher", "publish --snapshot default", API_KEY_ENV),
        InvalidCase("reader", "runs", API_KEY_ENV),
        InvalidCase("republisher", "location republish --reason refresh", API_KEY_ENV),
        InvalidCase("location", "location-worker serve", "DAGNET_LOCATION_TOKEN"),
    ],
    ids=lambda case: case.description,
)
def test_given_a_machine_key_when_the_checkout_selects_a_server_then_no_request_leaves(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: InvalidCase
) -> None:
    monkeypatch.setenv(test_case.expected_error, "example-key")
    monkeypatch.delenv("DAGNET_CONTROL_SERVER", raising=False)
    with replies([{}]) as (endpoint, requests):
        origin: str = endpoint.removesuffix("/control")
        (tmp_path / "dagnet_project.toml").write_text(
            'default_target = "dev"\n[control]\n'
            f'server = "{origin}"\nlocation = "{uuid4()}"\n[targets.dev.control]\nallow_http_login = true\n'
        )
        result: subprocess.CompletedProcess[str] = subprocess.run(
            [Path(sys.executable).with_name("dgn"), *test_case.item.split()],
            cwd=tmp_path,
            capture_output=True,
            text=True,
            timeout=10,
        )
    assert result.returncode == 2, result.stderr
    assert f"{test_case.expected_error} requires an explicit --server" in result.stderr
    assert not requests


@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 1)], ids=lambda case: case.description
)
def test_given_a_machine_key_when_the_operator_names_a_server_then_the_project_cannot_redirect_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: PayloadCase
) -> None:
    monkeypatch.setenv(API_KEY_ENV, "example-key")
    page: dict = {"runs": [], "unreadable": []}
    with replies([page]) as (project, unexpected), replies([page]) as (server, sent):
        monkeypatch.setenv("DAGNET_CONTROL_SERVER", server.removesuffix("/control"))
        (tmp_path / "dagnet_project.toml").write_text(
            f'default_target = "{test_case.description}"\n[control]\n'
            f'server = "{project.removesuffix("/control")}"\nlocation = "{uuid4()}"\n'
        )
        output: bytes = subprocess.check_output(
            [Path(sys.executable).with_name("dgn"), "runs", "--json"],
            cwd=tmp_path,
            timeout=10,
        )
    assert json.loads(output) == []
    assert len(sent) == test_case.expected_size
    assert not unexpected


@pytest.mark.parametrize(
    "test_case",
    [
        InvalidCase("outside a project", "", "requires --allow-http-login"),
        InvalidCase(
            "server did not opt in",
            "--allow-http-login",
            "does not allow plain-HTTP sign-in",
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_http_when_either_opt_in_is_missing_then_no_browser_code_is_shown(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: InvalidCase
) -> None:
    with replies([{}]) as (endpoint, requests):
        result: subprocess.CompletedProcess[str] = subprocess.run(
            [
                str(Path(sys.executable).with_name("dgn")),
                "login",
                "--server",
                endpoint.removesuffix("/control"),
                *test_case.item.split(),
            ],
            cwd=tmp_path,
            capture_output=True,
            text=True,
            timeout=10,
        )
    assert result.returncode == 1
    assert test_case.expected_error in result.stderr
    assert "Verification code" not in result.stderr
    assert len(requests) == int(bool(test_case.item))


@pytest.mark.skipif(sys.platform != "linux", reason="isolated Linux credential file")
@pytest.mark.parametrize(
    "test_case",
    [
        InvalidCase(
            "no consent",
            "http",
            "plain-HTTP sign-in requires allow_http_login = true in [targets.<name>.control]; outside a project it requires --allow-http-login",
        ),
        InvalidCase(
            "project overrides flag",
            "http --allow-http-login",
            "plain-HTTP sign-in requires",
        ),
        InvalidCase("secure origin", "https", "not signed in; run dgn login"),
    ],
    ids=lambda case: case.description,
)
def test_given_no_target_consent_when_reading_sensor_events_then_only_https_checks_for_a_session(
    tmp_path: Path, test_case: InvalidCase
) -> None:
    (tmp_path / "dagnet_project.toml").write_text(
        'default_target = "dev"\n[targets.dev]\n'
    )
    scheme, *flags = test_case.item.split()
    result: subprocess.CompletedProcess[str] = subprocess.run(
        [
            Path(sys.executable).with_name("dgn"),
            "sensor",
            "try",
            "orders",
            "--server",
            f"{scheme}://127.0.0.1:1",
            "--location-id",
            str(uuid4()),
            *flags,
        ],
        cwd=tmp_path,
        env={"HOME": str(tmp_path)},
        check=False,
        capture_output=True,
        text=True,
        timeout=10,
    )
    assert result.returncode != 0
    assert test_case.expected_error in result.stderr
    assert "Warning: plain HTTP" not in result.stderr


@pytest.mark.skipif(sys.platform != "linux", reason="isolated Linux credential file")
@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 2)], ids=lambda case: case.description
)
def test_given_target_consent_when_reading_sensor_events_then_each_request_warns_and_signs_in(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    dgn: Path = Path(sys.executable).with_name("dgn")
    expires = "2099-01-01T00:00:00Z"
    flow: dict = {"browser_code": f"{uuid4()}.{'a' * 64}", "expires_at": expires}
    identity: dict = {
        "session_id": str(uuid4()),
        "principal_id": str(uuid4()),
        "expires_at": expires,
    }
    session: dict = {"identity": identity, "bearer": "example-session"}
    events: dict = {
        "events": [],
        "function": test_case.description,
        "timeout_seconds": 5,
    }
    sent: list = []
    with replies(
        [flow, session, identity, *([events] * test_case.expected_size)],
        headers=(("dagnet-http-login", "allowed"),),
        receive=lambda headers: sent.append(headers.get("Authorization")),
    ) as (endpoint, requests):
        origin: str = endpoint.removesuffix("/control")
        (tmp_path / "dagnet_project.toml").write_text(
            'default_target = "dev"\n[targets.dev]\n[targets.local.control]\nallow_http_login = true\n'
        )
        scope: list[str] = ["--server", origin, "--target", "local"]
        subprocess.run(
            [dgn, "login", "--no-browser", *scope],
            cwd=tmp_path,
            env={"HOME": str(tmp_path)},
            check=True,
            timeout=10,
        )
        location: str = str(uuid4())
        for _ in range(test_case.expected_size):
            result: subprocess.CompletedProcess[str] = subprocess.run(
                [
                    dgn,
                    "sensor",
                    "try",
                    test_case.description,
                    "--location-id",
                    location,
                    *scope,
                ],
                cwd=tmp_path,
                env={"HOME": str(tmp_path)},
                check=False,
                capture_output=True,
                text=True,
                timeout=10,
            )
            assert result.returncode == 0, result.stderr
            assert (
                result.stderr.count(
                    "Warning: plain HTTP exposes your CLI session to anyone who can read network traffic."
                )
                == 1
            )
            assert "Warning" not in result.stdout
        assert len(requests) == 3 + test_case.expected_size
        assert sent[3:] == ["Session example-session"] * test_case.expected_size


@pytest.mark.parametrize(
    "test_case", [PayloadCase("dev", 1)], ids=lambda case: case.description
)
def test_given_an_ssh_shell_when_the_target_allows_http_then_it_only_prints_the_link(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: PayloadCase
) -> None:
    monkeypatch.setenv("SSH_CONNECTION", "remote")
    monkeypatch.setenv("DISPLAY", ":1")
    monkeypatch.setenv("PATH", str(tmp_path))
    code = f"{uuid4()}.{'a' * 64}"
    flow: dict = {"browser_code": code, "expires_at": "2020-01-01T00:00:00Z"}
    with replies([flow], headers=(("dagnet-http-login", "allowed"),)) as (
        endpoint,
        requests,
    ):
        origin: str = endpoint.removesuffix("/control")
        (tmp_path / "dagnet_project.toml").write_text(
            f'[targets.{test_case.description}.control]\nallow_http_login = true\n[control]\nserver = "{origin}"\n'
        )
        result: subprocess.CompletedProcess[str] = subprocess.run(
            [
                str(Path(sys.executable).with_name("dgn")),
                "login",
                "--target",
                test_case.description,
            ],
            cwd=tmp_path,
            capture_output=True,
            text=True,
            timeout=10,
        )
    assert result.returncode == 1
    assert "Warning: plain HTTP" in result.stderr
    assert f"Open {origin}/auth/cli#{code}" in result.stderr
    assert "Verification code: AAAAAAAA" in result.stderr
    assert "Could not open" not in result.stderr
    assert "expired" in result.stderr
    assert len(requests) == test_case.expected_size


@pytest.mark.parametrize(
    "test_case",
    [
        InvalidCase("browser", "login --no-browser", "login failed"),
        InvalidCase("status", "login status", "login failed"),
        InvalidCase("logout", "logout", "logout failed"),
    ],
    ids=lambda case: case.description,
)
def test_given_an_invalid_origin_when_using_person_commands_then_no_project_is_loaded(
    tmp_path: Path, test_case: InvalidCase
) -> None:
    (tmp_path / "dagnet_project.toml").write_text("broken [")
    result: subprocess.CompletedProcess[str] = subprocess.run(
        [
            str(Path(sys.executable).with_name("dgn")),
            *test_case.item.split(),
            "--server",
            "https://orders.example.com/invalid",
        ],
        cwd=tmp_path,
        capture_output=True,
        text=True,
    )
    assert result.returncode == 1
    assert result.stdout == ""
    assert test_case.expected_error in result.stderr
    assert "origin without credentials, path, query or fragment" in result.stderr
    assert not (tmp_path / ".dagnet").exists()


@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 3)], ids=lambda case: case.description
)
def test_given_a_failed_run_when_reading_then_details_and_logs_use_its_location(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: PayloadCase
) -> None:
    monkeypatch.delenv(API_KEY_ENV, raising=False)
    run_id: str = str(uuid4())
    location: str = str(uuid4())
    timestamp: str = "2026-01-01T00:00:00Z"
    run: dict = {
        "run_id": run_id,
        "job_key": test_case.description,
        "kind": "job",
        "status": "failed",
        "queued_at": timestamp,
        "started_at": timestamp,
        "ended_at": "2026-01-01T00:01:01Z",
        "status_reason": "missing input",
        "last_event_storage_id": 4,
        "priority": test_case.expected_size,
    }
    node: str = "asset:orders"
    line: dict = {
        "number": 1,
        "node_key": node,
        "stream": "stdout",
        "text": "starting orders",
        "at": timestamp,
    }
    answers: list = [
        {"runs": [run], "unreadable": []},
        {"version": 4, "full": True, "run_ids": [run_id], "runs": [run]},
        [{"node_key": node, "status": "failed"}],
        [{"job_key": "orders", "node_key": None, "blocked_node_count": 2}],
        {"node_key": node, "message": "input disappeared"},
        {"rows": [{"kind": "line", "line": line}], "line_count": 1, "from": 1, "to": 2},
    ]
    with replies(answers) as (endpoint, requests):
        executable: str = str(Path(sys.executable).with_name("dgn"))
        scope: list[str] = [
            "--server",
            endpoint.removesuffix("/control"),
            "--location-id",
            location,
            "--target",
            "dev",
        ]
        listing: str = subprocess.check_output(
            [executable, "runs", "--json", *scope], cwd=tmp_path, text=True
        )
        details: str = subprocess.check_output(
            [executable, "runs", "show", run_id, *scope], cwd=tmp_path, text=True
        )
        logs: str = subprocess.check_output(
            [executable, "logs", run_id, *scope], cwd=tmp_path, text=True
        )
    assert json.loads(listing) == [run]
    assert "1m 1s" in details
    assert "before any node  held back 2 nodes" in details
    assert "input disappeared" in details
    assert f"Output: dgn logs {run_id} --node {node}" in details
    assert logs == "starting orders\n"
    assert not answers
    assert all(
        path.startswith(f"/api/control/locations/{location}/targets/dev/runs")
        for _, path, _ in requests
    )


@pytest.mark.parametrize(
    "test_case",
    [PayloadCase("published", 0), PayloadCase("expired", 1)],
    ids=lambda case: case.description,
)
def test_given_a_pending_republish_when_waiting_then_only_the_submitted_request_is_read(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: PayloadCase
) -> None:
    monkeypatch.setenv(API_KEY_ENV, "local-test-key")
    location: str = str(uuid4())
    request: str = str(uuid4())
    pending: dict = {
        "request_id": request,
        "location_id": location,
        "target": "dev",
        "state": "pending",
        "requested_by": "orders",
        "reason": "refresh orders",
        "requested_at": "2026-01-01T00:00:00Z",
        "expires_at": "2026-01-01T00:10:00Z",
    }
    with replies([pending, {**pending, "state": test_case.description}]) as (
        endpoint,
        requests,
    ):
        result: subprocess.CompletedProcess[str] = subprocess.run(
            [
                str(Path(sys.executable).with_name("dgn")),
                "location",
                "republish",
                "--server",
                endpoint.removesuffix("/control"),
                "--location-id",
                location,
                "--target",
                "dev",
                "--wait",
                "--timeout",
                "10",
                "--reason",
                pending["reason"],
            ],
            cwd=tmp_path,
            capture_output=True,
            text=True,
            timeout=15,
        )
    assert result.returncode == test_case.expected_size, result.stderr
    assert json.loads(result.stdout)["state"] == test_case.description
    path: str = f"/api/control/locations/{location}/targets/dev/republish"
    submitted: dict = json.loads(requests[0][2])
    assert [(method, url.partition("?")[0]) for method, url, _ in requests] == [
        ("POST", path),
        ("GET", f"{path}/{submitted['request_id']}"),
    ]
    assert submitted["reason"] == pending["reason"]
    assert "local-test-key" not in result.stderr + result.stdout
