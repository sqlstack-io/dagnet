"""Check the installed product, outside the repository and without the fixture host."""

import json
import os
import re
import shutil
import socket
import sqlite3
import subprocess
import sys
import time
from contextlib import ExitStack, closing
from importlib.metadata import distribution
from importlib.util import find_spec
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.error import URLError
from urllib.request import Request, urlopen
from uuid import UUID

# Remove each command here when it lands. Its disappearance must then fail CI.
EXPECTED_MISSING = {"server", "admin", "login", "publish", "worker", "runs", "logs"}


def stop(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def wait_for(read, process, seconds=20):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if value := read():
            return value
        assert process.poll() is None, "dgn exited before the requested state"
        time.sleep(0.1)
    raise TimeoutError("dgn did not reach the requested state")


def serving(origin):
    try:
        with urlopen(origin + "/livez", timeout=2) as response:
            return response.status == 200 and response.read().strip() == b"ok"
    except URLError:
        return False


def main() -> None:
    import dagnet

    assert find_spec("sqlbuild") is None and find_spec("sqlbuild_cli") is None
    if sys.flags.optimize:
        raise RuntimeError("readiness assertions must be enabled")
    assert (
        Path(dagnet.__file__).resolve()
        == distribution("dagnet").locate_file("dagnet/__init__.py").resolve()
    )
    executable = Path(sys.executable).with_name("dgn")
    assert executable.is_file()
    with TemporaryDirectory() as directory, ExitStack() as cleanup:
        root = Path(directory)
        project = shutil.copytree(
            Path(__file__).resolve().with_name("orders"), root / "orders"
        )
        database = root / "control.sqlite3"
        env = {
            "HOME": directory,
            "ORDER_COUNT": "17",
            "PATH": os.environ["PATH"],
            "DAGNET_CONTROL_DATABASE_URL": str(database),
        }

        def run(*args):
            return subprocess.run(
                [executable, *args],
                check=False,
                cwd=project,
                env=env,
                capture_output=True,
                text=True,
                timeout=60,
            )

        def invoke(*args):
            result = run(*args)
            result.check_returncode()
            return result.stdout

        def start(*args):
            output = root / f"{args[0]}.log"
            with output.open("wb") as log:
                process = subprocess.Popen(
                    [executable, *args],
                    cwd=project,
                    env=env,
                    stdout=log,
                    stderr=subprocess.STDOUT,
                )
            cleanup.callback(stop, process)
            return process, output

        assert "build" in invoke("--help")
        print("PASS installed dgn", flush=True)
        project_ticket = (
            "dgn build runs checks, providers, retries and a project folder"
        )
        has_check = hasattr(dagnet, "check")
        print(
            "PASS check export"
            if has_check
            else f"XFAIL check export: {project_ticket}"
        )
        result = run("build", "--target", "local", "--json")
        if result.returncode == 1 and result.stderr.splitlines()[-1:] == [
            "Build failed: No assets found in project.py"
        ]:
            print(f"XFAIL project build: {project_ticket} (missing discovery)")
        elif (
            not has_check
            and result.returncode == 1
            and "cannot import name 'check' from 'dagnet'" in result.stderr
        ):
            print(f"XFAIL project build: {project_ticket} (missing check)")
        else:
            result.check_returncode()
            build = json.loads(result.stdout)
            assert "orders" in build["assets"]
            assert build["checks"]["counted"]["status"] == "pass"
            print("PASS project discovery and execution")

        # Only a missing command is expected. A registered command that fails is a regression.
        missing = set()
        for command in (
            "server",
            "admin",
            "login",
            "publish",
            "worker",
            "runs",
            "logs",
        ):
            probe = run(command, "--help")
            if probe.returncode == 2 and f"invalid choice: '{command}'" in probe.stderr:
                missing.add(command)
            else:
                probe.check_returncode()
                assert command in probe.stdout

        assert missing == EXPECTED_MISSING, (
            f"Update readiness expectations: {missing ^ EXPECTED_MISSING}"
        )

        def blocked(step, commands, owner):
            absent = missing.intersection(commands)
            if absent:
                print(f"XFAIL {step}: {owner} (missing {', '.join(sorted(absent))})")
            return bool(absent)

        shared = "dgn gets the non-SQL commands on the shared front end"
        server_blocked = blocked("server", ["server"], shared)
        blocked("UI", ["server"], "a runnable app served by dgn server")
        commands = ["server", "admin", "login"]
        login_blocked = blocked(
            "sign-in",
            commands,
            "one sign-in model for people, locations, workers and pipelines",
        )
        commands.append("publish")
        publish_blocked = blocked(
            "snapshot", commands, "dgn publish and named snapshots"
        )
        commands.append("worker")
        worker_blocked = blocked("claim and run", commands, shared)
        runs_blocked = blocked("run record", [*commands, "runs"], shared)
        logs_blocked = blocked("compute log", [*commands, "logs"], shared)
        if server_blocked:
            return

        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            port = listener.getsockname()[1]
        origin = f"http://127.0.0.1:{port}"
        config = root / "server.toml"
        config.write_text(f'''[server]
host = "127.0.0.1"
port = {port}
allow_http_login = true
[trusted_proxy]
origin = "{origin}"
username_header = "X-Dagnet-User"
trusted_peers = ["127.0.0.1"]
''')
        server, _ = start("server", "--config", str(config))
        wait_for(lambda: serving(origin), server)
        db = cleanup.enter_context(
            closing(sqlite3.connect(f"file:{database}?mode=ro", uri=True))
        )
        assert db.execute("SELECT COUNT(*) FROM dgn_installation").fetchone() == (1,)
        print("PASS server")
        with urlopen(origin + "/", timeout=5) as page:
            assert page.headers.get_content_type() == "text/html"
            html = page.read().decode()
            assert "dagnet" in html.lower() and "<script" in html
        print("PASS UI")
        if login_blocked:
            return

        # A recovery grant revokes existing sessions. Provision and grant before CLI approval.
        with urlopen(
            Request(
                origin + "/api/control/bootstrap", headers={"X-Dagnet-User": "orders"}
            ),
            timeout=5,
        ) as response:
            assert response.status == 200
        (person,) = db.execute(
            "SELECT principal_id FROM dgn_principals WHERE name='orders'"
        ).fetchone()
        invoke("admin", "grant-admin", person)
        login, output = start("login", "--server", origin, "--no-browser")
        code = wait_for(
            lambda: re.search(
                re.escape(origin) + r"/auth/cli#([\w-]+)", output.read_text()
            ),
            login,
        )[1]
        approval = Request(
            origin + "/api/auth/cli/approve",
            data=json.dumps({"browser_code": code, "approve": True}).encode(),
            headers={
                "Origin": origin,
                "X-Dagnet-User": "orders",
                "Content-Type": "application/json",
            },
        )
        with urlopen(approval, timeout=5) as response:
            assert response.status == 204
        assert login.wait(timeout=20) == 0
        assert (
            json.loads(invoke("login", "status", "--server", origin))["principal_id"]
            == person
        )
        print("PASS sign-in")
        if publish_blocked:
            return
        location = json.loads(invoke("admin", "create-location", "orders", "--json"))[
            "location_id"
        ]
        scope = ["--server", origin, "--location-id", location, "--target", "local"]
        invoke("publish", *scope)
        (snapshot,) = db.execute(
            "SELECT snapshot_id FROM dgn_current_snapshots WHERE location_id=? AND target='local'",
            (location,),
        ).fetchone()
        assert (
            db.execute(
                "SELECT COUNT(*) FROM dgn_snapshot_nodes WHERE snapshot_id=?",
                (snapshot,),
            ).fetchone()[0]
            >= 2
        )
        print("PASS snapshot")
        if worker_blocked:
            return
        worker, _ = start("worker", *scope)
        (run_id,) = wait_for(
            lambda: db.execute(
                "SELECT run_id FROM dgn_runs WHERE snapshot_id=? AND job_key='orders_job' AND origin='schedule' AND status='success' AND started_at IS NOT NULL AND ended_at IS NOT NULL AND worker_instance IS NULL",
                (snapshot,),
            ).fetchone(),
            worker,
            seconds=150,
        )
        UUID(run_id)
        print("PASS claim and run")
        if not runs_blocked:
            run_record = json.loads(invoke("runs", "show", run_id, *scope, "--json"))
            assert run_record["run_id"] == run_id and run_record["status"] == "success"
            print("PASS run record")
        if not logs_blocked:
            assert "verified 17 orders" in invoke("logs", run_id, *scope)
            print("PASS compute log")


if __name__ == "__main__":
    main()
