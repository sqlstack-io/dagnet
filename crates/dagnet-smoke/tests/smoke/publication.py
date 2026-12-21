"""Compare what a separate API client and SQLite reader see, without site packages."""

import json
import os
import secrets
import sqlite3
import subprocess
import sys
from contextlib import closing
from datetime import datetime
from http.client import HTTPConnection
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Timer
from urllib.parse import urlsplit
from uuid import uuid4


def exercise_resources(client, worker, dispatcher, identity):
    def request(path, token, expected, body=None, method="POST"):
        headers = {"Content-Type": "application/json"}
        if token:
            headers["Authorization"] = f"Bearer {token}"
        client.request(method, path if path.startswith("/") else f"/api/v1/{path}", json.dumps(body), headers)
        response = client.getresponse()
        data = response.read()
        assert response.status == expected, (response.status, data)
        if path == "/metrics" and expected == 200:
            return data.decode()
        return json.loads(data) if data else None

    base = f"workers/{identity}"
    assert request(f"{base}/protocol", worker, 200, method="GET") == 1
    request(f"{base}/protocol", dispatcher, 403, method="GET")
    report = {
        "worker_id": identity,
        "pool": "compute",
        "enforcement": "watchdog",
        "units": [
            {
                "kind": "gpu",
                "unit_id": "gpu:0",
                "capacity_micros": 1000000,
                "divisible": True,
                "memory_bytes": 16,
                "attributes": {"model": "A"},
            }
        ],
    }
    request(f"{base}/heartbeat", None, 403, report)
    request(f"{base}/heartbeat", dispatcher, 403, report)
    request(f"{base}/heartbeat", worker, 403, dict(report, pool="other"))
    request(f"{base}/heartbeat", worker, 204, report)
    task = {
        "pool": "compute",
        "task_id": str(uuid4()),
        "placement_timeout_ms": 30000,
        "request": {
            "node": "orders",
            "resources": {
                "gpu": {
                    "amount_micros": 500000,
                    "memory_bytes": 6,
                    "attributes": {"model": ["A"]},
                }
            },
        },
    }
    request("tasks", worker, 403, task)
    request("tasks", dispatcher, 403, dict(task, pool="other"))
    request("tasks", dispatcher, 202, task)
    demand = "/api/resources/demand"
    request(demand, worker, 403, method="GET")
    request("/metrics", None, 403, method="GET")
    assert request(demand, dispatcher, 200, method="GET") == {"gpu": 1}
    assert 'dgn_pending_tasks{kind="gpu"} 1\n' in request("/metrics", dispatcher, 200, method="GET")
    path = f"tasks/{task['task_id']}"
    request(path, worker, 403, method="GET")
    assert request(path, dispatcher, 200, method="GET") == "waiting"
    request(f"workers/{uuid4()}/claim", worker, 403)
    claim = request(f"{base}/claim", worker, 200)
    request(f"{base}/deregister", worker, 409)
    assert request(demand, dispatcher, 200, method="GET") == {}
    assert claim["task_id"] == task["task_id"]
    assert claim["grants"] == [
        {"unit_id": "gpu:0", "amount_micros": 500000, "memory_bytes": 6}
    ]
    stale = dict(claim, lease_id=str(uuid4()))
    request(f"{base}/finish", worker, 409, dict(claim=stale, outcome="succeeded"))
    assert request(path, dispatcher, 200, method="GET") == "running"
    request(f"{base}/finish", worker, 204, dict(claim=claim, outcome="failed"))
    assert request(path, dispatcher, 200, method="GET") == "failed"
    expired = dict(task, task_id=str(uuid4()), placement_timeout_ms=0)
    request("tasks", dispatcher, 202, expired)
    assert request(f"tasks/{expired['task_id']}", dispatcher, 200, method="GET") == "timed_out"
    assert request(f"{base}/claim", worker, 200) is None
    assert request(demand, dispatcher, 200, method="GET") == {}
    request(f"{base}/deregister", worker, 204)
    request(f"{base}/heartbeat", worker, 409, report)
    request("tasks", dispatcher, 400, dict(task, task_id=str(uuid4())))
    task["request"]["resources"]["gpu"]["attributes"]["model"] = ["B"]
    request("tasks", dispatcher, 202, dict(task, task_id=str(uuid4())))
    assert request(demand, dispatcher, 200, method="GET") == {"gpu": 1}


def publish(root, resources=False):
    worker, dispatcher, identity = (
        secrets.token_hex(),
        secrets.token_hex(),
        str(uuid4()),
    )
    env = {}
    if resources:
        env["DGN_SMOKE_PRINCIPALS"] = json.dumps(
            {
                worker: {"Worker": {"worker_id": identity, "pool": "compute"}},
                dispatcher: {"Dispatcher": {"pool": "compute", "scale_from_zero": [[{
                    "kind": "gpu", "unit_id": "gpu:0", "capacity_micros": 1000000,
                    "divisible": True, "memory_bytes": 16, "attributes": {"model": "B"},
                }]]}},
            }
        )
    with subprocess.Popen(
        [sys.argv[1], "dev"], cwd=root, env=env, stdout=subprocess.PIPE, text=True
    ) as server:
        timeout = Timer(30, server.kill)
        timeout.start()
        try:
            url = urlsplit(server.stdout.readline().strip())
            assert url.hostname == "127.0.0.1" and url.port
            with closing(HTTPConnection(url.hostname, url.port, timeout=5)) as client:
                client.request("GET", "/api/snapshot")
                response = client.getresponse()
                assert response.status == 200
                snapshot = json.load(response)
                if resources:
                    exercise_resources(client, worker, dispatcher, identity)
        finally:
            timeout.cancel()
            server.kill()
    assert snapshot["plan"]["order"] == ["orders", "balanced"]
    assert snapshot["job"]["asset"] == "orders"
    due = datetime.fromisoformat(snapshot["schedule"]["next"])
    assert (due.hour, due.minute) == (6, 15)
    return snapshot


with TemporaryDirectory() as directory:
    root = Path(directory)
    fixture = Path(__file__).parent
    (root / "project.py").write_bytes((fixture / "project.py").read_bytes())
    declaration = (fixture / "job.toml").read_text()
    job = root / "job.toml"
    job.write_text(declaration)
    plan = subprocess.check_output([sys.argv[1], "plan"], cwd=root, env={}, timeout=10)
    build = subprocess.check_output(
        [sys.argv[1], "build"], cwd=root, env={"PATH": os.environ["PATH"]}, timeout=10
    )
    assert json.loads(build) == {"orders": 10, "balanced": True}
    first = publish(root)
    assert first["plan"] == json.loads(plan)
    for invalid, message in (
        (declaration.replace('"orders"', '"balanced"'), b"unknown job asset: balanced"),
        (declaration.replace("UTC", "Invalid/Zone"), b"invalid IANA time zone"),
    ):
        job.write_text(invalid)
        rejected = subprocess.run(
            [sys.argv[1], "dev"],
            cwd=root,
            env={},
            capture_output=True,
            timeout=10,
            check=False,
        )
        assert rejected.returncode and message in rejected.stderr, rejected.stderr
    job.write_text(declaration.replace("daily_orders", "morning_orders"))
    second = publish(root)
    assert {p.name for p in root.iterdir()} == {"project.py", "job.toml", ".dagnet"}
    with closing(sqlite3.connect(root / ".dagnet" / "control.sqlite3")) as store:
        tables = store.execute(
            "SELECT name FROM sqlite_schema WHERE type = 'table'"
        ).fetchall()
        assert tables == [("dgn_snapshots",)], tables
        rows = store.execute("SELECT snapshot FROM dgn_snapshots ORDER BY id")
        assert [json.loads(row[0]) for row in rows] == [first, second]
    publish(root, resources=True)
    print(json.dumps([first["job"]["name"], second["job"]["name"]]))
