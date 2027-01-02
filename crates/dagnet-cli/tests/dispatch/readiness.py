"""Check the installed product, outside the repository and without the fixture host."""

import argparse
import hashlib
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
from datetime import UTC, datetime, timedelta
from importlib.metadata import distribution
from importlib.util import find_spec
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen
from uuid import UUID, uuid4, uuid5

API_KEY_ENV = "DAGNET_API_KEY"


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
        if process.poll() is not None:
            log = getattr(process, "log", None)
            raise AssertionError(
                "dgn exited before the requested state"
                + (f":\n{log.read_text(errors='replace')}" if log else "")
            )
        time.sleep(0.1)
    raise TimeoutError("dgn did not reach the requested state")


def serving(origin):
    try:
        with urlopen(origin + "/api/openapi.json", timeout=2) as response:
            assert "openapi" in json.load(response)
        with urlopen(origin + "/livez", timeout=2) as response:
            return response.status == 200 and response.read().strip() == b"ok"
    except URLError:
        return False


def main(group_case=None, *, postgres=None) -> None:
    fail_rebuild = group_case == "failed_rebuild"
    changed_plan = group_case == "changed_plan"
    missing = group_case == "missing_rebuild"
    concurrent = missing or group_case == "concurrent_writer"
    rebuild = concurrent or group_case in {"rebuild", "failed_rebuild", "changed_plan"}
    retry_resources = group_case == "retry_resources"
    if rebuild or retry_resources:
        group_case = "retry"
    import dagnet
    from dagnet.cli.constants import LOCATION_TOKEN_ENV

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
            "DAGNET_CONTROL_DATABASE_URL": postgres or str(database),
        }

        previous = group_case == "historical_limits"
        publication_cli = Path(os.environ["PREVIOUS_DGN"]) if previous else executable

        def run(*args, program=executable):
            return subprocess.run(
                [program, *args],
                check=False,
                cwd=project,
                env=env,
                capture_output=True,
                text=True,
                timeout=60,
            )

        def invoke(*args):
            # Admin commands open and migrate the store. Only the old release may do that before upgrade.
            result = run(*args, program=publication_cli if args[0] == "admin" else executable)
            assert result.returncode == 0, (args, result.stderr)
            return result.stdout

        def start(*args, cwd=project, program=executable):
            output = root / f"{args[0]}.log"
            with output.open("wb") as log:
                process = subprocess.Popen(
                    [program, *args],
                    cwd=cwd,
                    env=env,
                    stdout=log,
                    stderr=subprocess.STDOUT,
                )
            process.log = output
            cleanup.callback(stop, process)
            return process, output

        if not group_case:
            assert "build" in invoke("--help")
            print("PASS installed dgn", flush=True)
            build = json.loads(invoke("build", "--json"))
            assert "orders" in build["assets"]
            assert build["checks"]["counted"]["status"] == "pass"
            print("PASS project discovery and execution")

            for command in (
                "server",
                "scheduler",
                "dev",
                "sensor",
                "admin",
                "login",
                "logout",
                "publish",
                "location",
                "runs",
                "logs",
                "plan",
                "check",
                "dag",
                "debug",
                "init",
                "janitor",
            ):
                assert command in invoke(command, "--help")
            assert "serve" in invoke("location-worker", "--help")
            rejected = run("location", "serve")
            assert rejected.returncode != 0 and "republish" in rejected.stderr, rejected.stderr
            print("PASS installed commands")

        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            port = listener.getsockname()[1]
        origin = f"http://127.0.0.1:{port}"
        with (project / "dagnet_project.toml").open("a") as settings:
            settings.write(
                f'\n[targets.local.control]\nallow_http_login = true\n[control]\nserver = "{origin}"\n'
            )
        location = json.loads(invoke("admin", "create-location", "orders", "--json"))[
            "location_id"
        ]
        config = root / "server.toml"
        objects = root / ("my objects" if group_case == "named_grants" else "objects")
        for settings, unknown in (
            ("[[launchers.local]]", "unknown field `launchers`"),
            ("[[launchers.docker]]", "unknown field `launchers`"),
            ("[[sandbox_workers.local]]\nmax_workers = 2", "unknown field `max_workers`"),
            ("[[sandbox_workers.docker]]\nmax_workers = 3", "unknown field `max_workers`"),
            ("[[sandbox_workers.local]]\npool_caps.api = 1", "unknown field `pool_caps`"),
            ("[[sandbox_workers.docker]]\npool_caps.api = 1", "unknown field `pool_caps`"),
            ("[server]\nmax_workers = 2", "unknown field `max_workers`"),
        ):
            config.write_text(settings)
            rejected = run("server", "--config", str(config))
            assert rejected.returncode != 0 and unknown in rejected.stderr, rejected.stderr
        config.write_text(f'''[server]
host = "127.0.0.1"
port = {port}
allow_http_login = true
stale_claim_timeout = "45m"
[targets.local]
artifact_store = "file://{objects.as_posix()}"
allow_named_snapshots = true
[[sandbox_workers.local]]
location = "orders"
target = "local"
server_url = "{origin}"
slots = {2 if rebuild or group_case in {"placement", "job_concurrency_limits"} else 1}
project_dir = {json.dumps(str(project))}
executable = {json.dumps(str(executable))}
[trusted_proxy]
origin = "{origin}"
username_header = "X-Dagnet-User"
trusted_peers = ["127.0.0.1"]
[retention]
scheduler_event_days = 30
''')
        launched = config.read_text()
        without_worker = launched.split("[[sandbox_workers.local]]")[0] + "[trusted_proxy]" + launched.split("[trusted_proxy]")[1]
        if group_case and group_case not in {"between", "retry", "inventory", "placement", "browser", "job_concurrency_limits", "sweep", "named_grants"}:
            config.write_text(without_worker)
        if group_case == "inventory":
            hardware = root / "hardware"
            hardware.mkdir(mode=0o700)
            driver = hardware / "nvidia-smi"
            driver.write_text("#!/bin/sh\necho '0, GPU-left, local, 4096, 3072'\necho '1, GPU-right, local, 4096, 3072'\n")
            driver.chmod(0o700)
            env["PATH"] = str(hardware) + os.pathsep + env["PATH"]
            probe = hardware / "board.py"
            probe.write_text('''from pathlib import Path
from dagnet.hardware import BoundEnvironment, LeaseBinder, ResourceProbe, ResourceUnit
class Board(ResourceProbe):
    kind = "fpga"
    def probe(self):
        return [ResourceUnit(unit_id="board", kind=self.kind, divisible=True, total_capacity=0.123457)]

class BoardBinder(LeaseBinder):
    kind = "fpga"
    def bind(self, lease):
        if lease.amount_microunits == 100000:
            raise ValueError("cannot configure board")
        if lease.amount_microunits == 90000:
            return BoundEnvironment(env={"BOARD": 42})
        if lease.amount_microunits == 80000:
            return BoundEnvironment(env={"OMP_NUM_THREADS": "2"})
        if lease.amount_microunits == 85000:
            return BoundEnvironment(env={"POLARS_MAX_THREADS": "2"})
        if lease.amount_microunits == 105000:
            return BoundEnvironment(env={"OMP_NUM_THREADS": "1", "POLARS_MAX_THREADS": "1"})
        return BoundEnvironment(env={"BOARD": lease.unit_id})
    def cleanup(self, lease):
        Path(__file__).with_name(str(lease.amount_microunits)).touch()
        if lease.amount_microunits in (90000, 110000, 115000):
            raise ValueError("cannot reset board")
''')
            probe.chmod(0o600)
            configured = config.read_text() + f'\n[hardware]\npaths = [{json.dumps(str(hardware))}]\n'
            config.write_text(configured.replace("[server]", '[server]\nmax_cancel_grace = "5s"'))
            invalid = run("server", "--config", str(config))
            assert invalid.returncode and "max_cancel_grace" in invalid.stderr, invalid
            config.write_text(configured)
        if group_case == "browser":
            env["DAGNET_TEST_STATEMENTS"] = str(root / "statements.jsonl")
        server, _ = start("server", "--config", str(config), program=publication_cli)
        env.pop("DAGNET_TEST_STATEMENTS", None)
        wait_for(lambda: serving(origin), server)
        if postgres:
            import psycopg

            db = cleanup.enter_context(psycopg.connect(postgres, autocommit=True))
            db.execute("SET default_transaction_read_only=on")
        else:
            db = cleanup.enter_context(
                closing(sqlite3.connect(f"file:{database}?mode=ro", uri=True))
            )

        def query(sql, *params):
            return db.execute(sql.replace("?", "%s") if postgres else sql, params)

        assert db.execute("SELECT COUNT(*) FROM dgn_installation").fetchone() == (1,)
        print("PASS server")
        with urlopen(origin + "/", timeout=5) as page:
            assert page.headers.get_content_type() == "text/html"
            html = page.read().decode()
            assert "dagnet" in html.lower() and "<script" in html
        entries = re.findall(r'''import\(["'](/[^"']+\.js)["']\)''', html)
        assert len(set(entries)) >= 2, "the installed UI must load the start and app modules"
        linked = re.findall(r'''(?:href|src)=["'](/[^"']+\.(?:js|css))["']''', html)
        for path in sorted(set(entries + linked)):
            types = {"text/css"} if path.endswith(".css") else {"text/javascript", "application/javascript"}
            with urlopen(origin + path, timeout=5) as asset:
                assert asset.headers.get_content_type() in types, path
                # The bundler can emit empty preloads, but the boot modules must execute.
                body = asset.read()
                if path in entries:
                    assert body.strip(), path
        print("PASS UI")

        headers = {
            "Origin": origin,
            "X-Dagnet-User": "orders",
            "Content-Type": "application/json",
        }
        try:
            with urlopen(
                Request(origin + "/api/admin/people", headers=headers), timeout=5
            ):
                raise AssertionError("A new proxy identity must not manage people")
        except HTTPError as error:
            assert error.code == 403
        (person,) = db.execute(
            "SELECT principal_id FROM dgn_principals WHERE name='orders'"
        ).fetchone()
        person = str(person)
        invoke("admin", "grant-admin", person)
        login, output = start("login", "--no-browser")
        code = wait_for(
            lambda: re.search(
                re.escape(origin) + r"/auth/cli#(\S+)", output.read_text()
            ),
            login,
        )[1]
        approval = Request(
            origin + "/api/auth/cli/approve",
            data=json.dumps({"browser_code": code, "approve": True}).encode(),
            headers=headers,
        )
        with urlopen(approval, timeout=5) as response:
            assert response.status == 204
        assert login.wait(timeout=20) == 0
        assert (
            json.loads(invoke("login", "status", "--server", origin))["principal_id"]
            == person
        )
        print("PASS sign-in")
        if group_case == "remote":
            sessions = f"{origin}/api/locations/{location}/targets/local/sandbox-workers/sessions"
            version = distribution("dagnet").version
            python = f"{sys.version_info.major}.{sys.version_info.minor}"

            def post(url, credential, payload, expected=200, release=version):
                request = Request(url, data=json.dumps(payload).encode(), headers={
                    "Authorization": f"Bearer {credential}", "Content-Type": "application/json", "X-Dagnet-Version": release,
                })
                try:
                    with urlopen(request, timeout=5) as reply:
                        assert reply.status == expected and reply.headers["Cache-Control"] == "no-store"
                        return json.load(reply)
                except HTTPError as error:
                    assert error.code == expected, (error.code, expected)
                    return error.read().decode()

            def account(name, role):
                return json.loads(invoke("admin", "create-service-account", name, "--role", role, "--json"))["key"]

            key = account("orders-worker", "admin")
            device = {"kind": "gpu", "unit_id": "first", "capacity_microunits": 1000000, "memory_bytes": 8589934592,
                      "live_free_bytes": 4294967296, "divisible": False, "attributes": {}}
            registration = {"host_id": str(uuid4()), "slots": 2, "enforcement": "watchdog", "devices": [device], "python_version": python}
            post(sessions, account("orders-operator", "operator"), registration, 403)
            mismatch = post(sessions, key, registration, 409, "0.0.1")
            assert version in mismatch and "0.0.1" in mismatch
            mismatch = post(sessions, key, {**registration, "python_version": "3.9"}, 409)
            assert python in mismatch and "3.9" in mismatch
            first = post(sessions, key, registration)
            second = post(sessions, key, {**registration, "host_id": str(uuid4())})
            assert first["session_token"] != second["session_token"]
            poll = f"{sessions}/{first['session_id']}/poll"
            token = first["session_token"]
            update = {"devices": [device, {**device, "unit_id": "second"}]}
            post(poll, key, update, 401)
            post(poll, second["session_token"], update, 401)
            post(poll.replace("/local/", "/other/"), token, update, 401)
            renewed = post(poll, token, update)
            assert "session_token" not in renewed and renewed["session_id"] == first["session_id"]
            assert query("SELECT COUNT(*) FROM dgn_sandbox_worker_units WHERE session_id=?", first["session_id"]).fetchone() == (2,)
            assert query("SELECT COUNT(*) FROM dgn_sandbox_worker_units WHERE session_id=?", second["session_id"]).fetchone() == (1,)
            assert query("SELECT slot_count,secret_hash FROM dgn_sandbox_worker_sessions WHERE session_id=?", first["session_id"]).fetchone() == (2, hashlib.sha256(token.encode()).hexdigest())
            post(sessions, key, registration, 400)
            with psycopg.connect(postgres) if postgres else closing(sqlite3.connect(database)) as writer:
                assert writer.execute("UPDATE dgn_sandbox_worker_sessions SET expires_at=last_seen_at WHERE session_id="
                                      + ("%s" if postgres else "?"), (second["session_id"],)).rowcount == 1
                writer.commit()
            old_poll = f"{sessions}/{second['session_id']}/poll"
            post(old_poll, second["session_token"], update, 401)
            host = query("SELECT host_id FROM dgn_sandbox_worker_sessions WHERE session_id=?", second["session_id"]).fetchone()[0]
            capacity = f"{origin}/api/locations/{location}/targets/local/capacity"
            with urlopen(Request(capacity, headers=headers), timeout=5) as reply:
                live = json.load(reply)
            assert len(live) == 2 and all(row["host_id"] == registration["host_id"] and "offline" not in row for row in live), live
            assert all(row["enforcement"] == "admission" for row in live), live
            with urlopen(Request(capacity + "?include_offline=true", headers=headers), timeout=5) as reply:
                units = json.load(reply)
            assert [row["host_id"] for row in units if row.get("offline")] == [str(host)], units
            assert [row for row in units if not row.get("offline")] == live
            replacement = post(sessions, key, {**registration, "host_id": str(host)})
            assert replacement["session_id"] != second["session_id"]
            post(old_poll, second["session_token"], update, 401)
            post(f"{sessions}/{replacement['session_id']}/poll", second["session_token"], update, 401)
            invoke("admin", "disable-service-account", "orders-worker", "--json")
            post(poll, token, {"devices": []}, 401)
            assert query("SELECT COUNT(*) FROM dgn_sandbox_worker_units WHERE session_id=?", first["session_id"]).fetchone() == (2,)
            print("PASS plain HTTP worker sessions, release, account and device isolation")
        if group_case == "inventory":
            capacity = f"{origin}/api/locations/{location}/targets/local/capacity"
            try:
                with urlopen(Request(capacity, headers={"X-Dagnet-User": "guest"}), timeout=5):
                    raise AssertionError("A guest must not see hardware")
            except HTTPError as error:
                assert error.code == 403, error
            with urlopen(Request(capacity, headers=headers), timeout=5) as reply:
                devices = json.load(reply)
            board = next(unit for unit in devices if unit["kind"] == "fpga")
            assert board["total_capacity"] == 0.123457 and board["divisible"], board
            assert board["enforcement"] == "admission", board
            processor = next(unit for unit in devices if unit["kind"] == "cpu")
            assert processor["enforcement"] == ("hard" if os.name == "nt" else "watchdog"), processor
            print("PASS worker registration after invalid configuration and capacity access")
        scope = ["--server", origin, "--location-id", location, "--target", "local"]
        env[LOCATION_TOKEN_ENV] = json.loads(
            invoke(
                "admin",
                "issue-location-token",
                location,
                "--expires-at",
                (datetime.now(UTC) + timedelta(hours=1)).isoformat(),
                "--json",
            )
        )["bearer"]
        location_command = "location" if previous else "location-worker"
        location_process, _ = start(location_command, "serve", *scope, program=publication_cli)
        location_token = env.pop(LOCATION_TOKEN_ENV)
        base = f"{origin}/api/control/locations/{location}/targets/local"

        def read(path):
            with urlopen(Request(base + path, headers=headers), timeout=5) as reply:
                return json.loads(reply.read())

        def submit_default():
            publish, report = start(
                "publish", "--snapshot", "default", "--no-browser", *scope, program=publication_cli
            )
            confirmation = wait_for(
                lambda: re.search(r"#publish:(\S+)", report.read_text()), publish
            )[1]
            decision = Request(
                origin + "/api/auth/cli/publication/decision",
                data=json.dumps([confirmation, True]).encode(),
                headers=headers,
            )
            with urlopen(decision, timeout=5) as response:
                assert response.status == 204
            return publish, report

        def publish_default():
            publish, _ = submit_default()
            assert publish.wait(timeout=60) == 0

        def launch(request, route="/api/control/runs", *, as_user="orders"):
            try:
                with urlopen(
                    Request(
                        origin + route,
                        data=json.dumps(request).encode(),
                        headers={**headers, "X-Dagnet-User": as_user},
                    ),
                    timeout=5,
                ) as reply:
                    return 200, json.loads(reply.read())
            except HTTPError as error:
                if error.code == 422 and error.headers.get_content_type() == "text/plain":
                    return error.code, error.read().decode()
                return error.code, json.loads(error.read())

        manual = {
            "run_id": str(uuid4()),
            "location_id": location,
            "target": "local",
            "job_key": "orders_job",
            "reason": "readiness",
            "priority": 0,
            "exclude": ["check:counted"],
        }
        nightly = {**manual, "run_id": str(uuid4()), "job_key": "nightly_job_group", "exclude": []}
        if group_case:
            jobs = project / "orchestration/jobs"
            scheduled = jobs / "orders_job.toml"
            scheduled.write_text(scheduled.read_text().split("schedule =")[0])
        if group_case == "named_grants":
            settings = project / "dagnet_project.toml"
            settings.write_text(settings.read_text().replace("file://.dagnet/orders", objects.as_uri()))
            roles = project / "roles.toml"
            roles.write_text(
                '[roles.daily]\ndescription="Run daily"\n[[roles.daily.grants]]\n'
                'nodes=["tag:daily"]\npermissions=["view","job.run","run.cancel","run.rerun"]\n'
            )
            publish_default()
            roles.write_text(roles.read_text().replace("tag:daily", "tag:weekly"))
            (jobs / "branch_job.toml").write_text(
                (jobs / "orders_only_job.toml").read_text().replace("orders_only_job", "branch_job")
            )
            orders = project / "python/nodes/orders.py"
            cached = orders.read_text().replace("@asset(", "@asset(cache=True,")
            orders.write_text(cached.replace('"daily"', '"weekly"'))
            invoke("publish", "--snapshot", "history", *scope)
            history = {**manual, "job_key": "branch_job", "exclude": [], "snapshot": "history"}
            assert launch(history)[0] == 200
            assert wait_for(lambda: query(
                "SELECT status FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", history["run_id"]
            ).fetchone(), location_process, 60) == ("success",)
            orders.write_text(cached)
            invoke("publish", "--snapshot", "history", *scope)
            invoke("publish", "--snapshot", "recent", *scope)
            for tag in ("daily", "weekly"):
                (project / f"python/nodes/{tag}_items.py").write_text(
                    f'from dagnet.assets import asset\n@asset(tags=["{tag}"])\n'
                    f'def {tag}_items(ctx):\n    """Count items."""\n    return 9\n'
                )
                (jobs / f"{tag}_job.toml").write_text(
                    f'name="{tag}_job"\ndescription="Count items"\nselect="{tag}_items"\n'
                )
            invoke("publish", "--snapshot", "review", *scope)
            orders.write_text(orders.read_text().replace('"daily"', '"weekly"'))
            invoke("publish", "--snapshot", "retagged", *scope)
            stop(location_process)
            # Keep launches queued while testing cancellation and rerun permissions.
            stop(server)
            config.write_text(without_worker)
            server, _ = start("server", "--config", str(config))
            wait_for(lambda: serving(origin), server)

            def guest_status(job):
                request = {**manual, "run_id": str(uuid4()), "job_key": job, "exclude": [], "snapshot": "review"}
                return launch(request, as_user="guest")[0]

            assert guest_status("branch_job") == 403
            with psycopg.connect(postgres) if postgres else closing(sqlite3.connect(database)) as writer:
                # A proxy login also assigns viewer, which would permit all historical reads.
                assert writer.execute(
                    "DELETE FROM dgn_role_assignments WHERE role_key='viewer' AND principal_id IN "
                    "(SELECT principal_id FROM dgn_principals WHERE name='guest')"
                ).rowcount == 1
                sql = (
                    "INSERT INTO dgn_role_assignments(assignment_id,principal_id,role_key,location_id,target,active_key) "
                    "SELECT ?,principal_id,'daily',?,'local','test_daily' FROM dgn_principals WHERE name='guest'"
                )
                assert writer.execute(sql.replace("?", "%s") if postgres else sql, (str(uuid4()), location)).rowcount == 1
                writer.commit()
            assert guest_status("branch_job") == 200
            assert guest_status("daily_job") == 200
            assert guest_status("weekly_job") == 403
            plan_route = "/api/control/runs/plan"
            preview = {**history, "run_id": str(uuid4()), "reuse": True}
            assert launch(preview, plan_route)[1]["reuse"]["asset:orders"]["source_run_id"] == history["run_id"]
            estimate = launch(preview, plan_route, as_user="guest")[1]["reuse"]["asset:orders"]
            assert estimate["outcome"] == "unknown_until_run" and not estimate.get("source_run_id"), estimate
            for name, job, allowed in (("retagged", "branch_job", False), ("review", "daily_job", True)):
                request = {**manual, "run_id": str(uuid4()), "job_key": job, "exclude": [], "snapshot": name}
                status, result = launch(request)
                assert status == 200, result
                source = result["run_id"]
                cancel = {"event_id": str(uuid4()), "run_id": source, "reason": "Stop queued job"}
                route = "/api/control/runs/cancel"
                expected = 200 if allowed else 403
                assert launch(cancel, route, as_user="guest")[0] == expected
                if not allowed:
                    assert launch(cancel, route)[0] == 200
                rerun = {"run_id": str(uuid4()), "source_run_id": source, "nodes": [],
                         "from_failure": False, "reason": "Retry job", "priority": 0}
                assert launch(rerun, "/api/control/runs/rerun", as_user="guest")[0] == expected
            print("PASS default grants on named snapshot jobs and assets")
            # Both summaries expire before the name does. Only the latest finish must survive pruning.
            older, newest = str(uuid4()), str(uuid4())
            for run_id in (older, newest):
                assert launch({**history, "run_id": run_id, "snapshot": "recent"})[0] == 200
                assert launch({**cancel, "event_id": str(uuid4()), "run_id": run_id}, route)[0] == 200
            stop(server)
            config.write_text(without_worker.replace("[retention]", "[retention]\nrun_summary_days = 15"))
            prefix, = query("SELECT requested_version FROM dgn_node_results WHERE run_id=? AND node_name='orders'", history["run_id"]).fetchone()
            version = objects / prefix
            manifest = version / "_manifest.json"
            assert json.loads(manifest.read_text())["version"].get("retention", "keep") == "keep"
            unrelated = version / "untracked.txt"
            unrelated.write_text("preserve")
            bundles = objects / "bundles"
            def bundle(name, generation):
                digest, = query("SELECT source->>'code_hash' FROM dgn_publications WHERE name=? AND generation=?", name, generation).fetchone()
                return bundles / f"{digest}.tar.zst"
            exclusive = bundle("history", 1)
            shared = bundle("history", 2)
            assert shared == bundle("recent", 1) and shared != exclusive and exclusive.is_file()
            old = (datetime.now(UTC) - timedelta(days=40)).isoformat()
            (root / "other").mkdir()
            with psycopg.connect(postgres) if postgres else closing(sqlite3.connect(database)) as writer:
                # A live publication recorded before a restart used another spelling of the same store.
                writer.execute(
                    "UPDATE dgn_publications SET source=jsonb_set(source,'{uri}',to_jsonb(replace(source->>'uri','/my objects/','/other/../my objects/'))) WHERE name='recent'"
                    if postgres else
                    "UPDATE dgn_publications SET source=json_set(source,'$.uri',replace(source->>'uri','/my objects/','/other/../my objects/')) WHERE name='recent'"
                )
                sql = "UPDATE dgn_publications SET requested_at=?, completed_at=? WHERE completed_at IS NOT NULL"
                writer.execute(sql.replace("?", "%s") if postgres else sql, (old, old))
                sql = "UPDATE dgn_runs SET queued_at=?, ended_at=? WHERE run_id=?"
                for run_id, age in ((history["run_id"], 40), (older, 25), (newest, 20)):
                    ended = (datetime.now(UTC) - timedelta(days=age)).isoformat()
                    writer.execute(sql.replace("?", "%s") if postgres else sql, (old, ended, run_id))
                writer.commit()
            server, _ = start("server", "--config", str(config))
            wait_for(lambda: serving(origin), server)
            wait_for(lambda: query("SELECT 1 FROM dgn_publications WHERE retired_at IS NOT NULL").fetchone(), server)
            assert query("SELECT name FROM dgn_publications WHERE retired_at IS NOT NULL").fetchall() == [("history",)] * 2
            wait_for(lambda: query("SELECT COUNT(*) FROM dgn_publications WHERE cleaned_at IS NOT NULL").fetchone() == (2,), server)
            wait_for(lambda: not query("SELECT 1 FROM dgn_runs WHERE run_id=?", older).fetchone(), server)
            assert query("SELECT 1 FROM dgn_runs WHERE run_id=?", newest).fetchone()
            assert not exclusive.exists()
            removed = not manifest.exists() and list(version.iterdir()) == [unrelated]
            retained = shared.is_file()
            assert launch({**history, "run_id": str(uuid4())})[0] != 200
            retry = {**rerun, "run_id": str(uuid4()), "source_run_id": history["run_id"]}
            assert launch(retry, "/api/control/runs/rerun")[0] != 200
            env[LOCATION_TOKEN_ENV] = location_token
            location_process, _ = start(location_command, "serve", *scope, program=publication_cli)
            del env[LOCATION_TOKEN_ENV]
            # Simulate interruption after object removal but before recording cleanup completion.
            with psycopg.connect(postgres) if postgres else closing(sqlite3.connect(database)) as writer:
                writer.execute("UPDATE dgn_publications SET cleaned_at=NULL WHERE name='history' AND generation=1")
                writer.commit()
            blocked = run("publish", "--snapshot", "history", *scope)
            assert removed and retained and blocked.returncode != 0, (removed, retained, blocked.returncode)
            assert "cleanup" in blocked.stderr, blocked.stderr
            stop(location_process)
            stop(server)
            server, _ = start("server", "--config", str(config))
            wait_for(lambda: serving(origin), server)
            wait_for(lambda: query("SELECT COUNT(*) FROM dgn_publications WHERE cleaned_at IS NOT NULL").fetchone() == (2,), server)
            env[LOCATION_TOKEN_ENV] = location_token
            location_process, _ = start(location_command, "serve", *scope, program=publication_cli)
            del env[LOCATION_TOKEN_ENV]
            invoke("publish", "--snapshot", "history", *scope)
            assert query("SELECT generation FROM dgn_publications WHERE name='history' AND retired_at IS NULL").fetchall() == [(3,)]
            assert launch({**history, "run_id": str(uuid4())})[0] == 200
            print("PASS idle retirement, active and recent runs, frozen rerun refusal and republish")
            return
        if group_case:
            (project / "orchestration/watch.py").unlink()
            nodes = project / "python/nodes"
            if previous:
                # The previous worker passes the slot record through to the server.
                with scheduled.open("a") as job:
                    job.write("\npools.api = { amount = 1, limit = 2 }\n")
                publish_default()
                assert launch(manual)[0] == 200
                snapshot = read("/jobs/orders_job")["snapshot_id"]
                stored = "SELECT CAST(definition_json AS TEXT) FROM dgn_jobs WHERE job_key='orders_job'"
                before = query(stored).fetchall()
                (definition,) = before
                old_job = json.loads(definition[0])
                assert old_job["pools"]["api"] == {"amount": 1, "limit": 2}
                stop(location_process)
                stop(server)
                server, _ = start("server", "--config", str(config))
                wait_for(lambda: serving(origin), server)
                detail = read("/jobs/orders_job")
                assert detail["snapshot_id"] == snapshot
                limit, = detail["job_concurrency_limits"]
                assert (limit["job_concurrency_limit"], limit["amount"], limit["limit"]) == ("api", 1, 2)
                assert manual["run_id"] in {row["run_id"] for row in read("/runs?limit=5")["runs"]}
                print("PASS stored job limits and run history survive upgrade")

                # Replay the old worker's output with the installed location client. A
                # different release would be refused before the server reads its graph.
                from dagnet._native import PublicationClient

                client = PublicationClient.for_target(origin, location_token, (location, "local"), True)
                for section, name in (("jobs", "orders_job"), ("job_groups", "nightly_job_group")):
                    graph = {"nodes": [{"id": key, "kind": "asset"} for key in old_job["selection"]],
                             "jobs": {"orders_job": old_job.copy()}}
                    if section == "job_groups":
                        graph[section] = {name: {"description": "Count orders", "jobs": ["orders_job"],
                                                 "pools": graph["jobs"]["orders_job"].pop("pools")}}
                    publish, report = submit_default()
                    pending = wait_for(lambda: json.loads(client.request(["pending"])), publish)
                    client.request(["default", "requests", pending["snapshot_id"]], json.dumps({"Ok": graph}))
                    assert publish.wait(timeout=60) != 0
                    assert f"Unknown field `{section}.{name}.pools`. Use `job_concurrency_limits` instead." in report.read_text()
                assert query(stored).fetchall() == before
                assert read("/jobs/orders_job")["snapshot_id"] == snapshot
                print("PASS new publication rejects old job limits without rewriting history")
                return
            if group_case == "sweep":
                marker = root / "attempts"
                (nodes / "items.py").write_text(f'''from pathlib import Path
from dagnet.assets import asset

@asset()
def items(ctx):
    """Fail until the second attempt."""
    marker = Path({str(marker)!r})
    with marker.open("a") as output:
        output.write("x")
    if marker.read_text() != "xx":
        raise ValueError("items unavailable")
    return 1
''')
                (jobs / "items_job.toml").write_text('name="items_job"\ndescription="Count items"\nselect="items"\n')
                group = project / "orchestration/job_groups/nightly_job_group.toml"
                group.write_text(group.read_text().replace('"counted_job"', '"items_job"') + '\n[retry]\nattempts=2\ndelay_seconds=2\n')
                local = run("build", "job_group:nightly_job_group")
                assert local.returncode and marker.read_text() == "x", local
                marker.unlink()
                publish_default()
                for expected in ("success", "failed"):
                    run_id = str(uuid4())
                    assert launch({**nightly, "run_id": run_id})[1]["applied"]
                    retry_id, started, ended = wait_for(lambda: query(
                        "SELECT b.run_id, b.started_at, a.ended_at FROM dgn_runs a JOIN dgn_runs b ON b.rerun_of_run_id=a.run_id WHERE a.run_id=? AND a.status='failed' AND b.status=?",
                        run_id, expected,
                    ).fetchone(), server, 90)
                    assert datetime.fromisoformat(str(started)) - datetime.fromisoformat(str(ended)) >= timedelta(seconds=2)
                    assert query("SELECT job_key FROM dgn_runs WHERE parent_run_id=?", retry_id).fetchall() == [("items_job",)]
                    assert not query("SELECT 1 FROM dgn_runs WHERE rerun_of_run_id=?", retry_id).fetchone()
                assert marker.read_text() == "xxxx"
                print("PASS delayed group sweep retries only unfinished work and stops at the attempt limit")
                marker.unlink()
                with (jobs / "items_job.toml").open("a") as job:
                    job.write("[retry]\nattempts=2\n")
                publish_default()
                for expected in ("success", "failed"):
                    run_id = str(uuid4())
                    assert launch({**manual, "run_id": run_id, "job_key": "items_job", "exclude": []})[1]["applied"]
                    wait_for(lambda: query("SELECT 1 FROM dgn_runs WHERE run_id=? AND status=?", run_id, expected).fetchone(), server, 90)
                    assert query("SELECT status FROM dgn_run_nodes WHERE run_id=? AND node_key='asset:items'", run_id).fetchall() == [(expected,)]
                    assert not query("SELECT 1 FROM dgn_runs WHERE rerun_of_run_id=?", run_id).fetchone()
                assert marker.read_text() == "xxxx"
                print("PASS job retries stay within one server run")
                # A missing input in the check job must stop even the independent items job.
                original_group = group.read_text()
                marker.unlink()
                group.write_text(group.read_text().split("[retry]")[0].replace('"orders_only_job"', '"counted_job"'))
                check = nodes / "verify.py"
                check.write_text(check.read_text().replace("python.nodes.orders import orders", "python.nodes.stock import stock")
                                 .replace("depends_on=orders", "depends_on=stock").replace("result_of(orders)", "result_of(stock)"))
                (nodes / "stock.py").write_text('from dagnet.assets import asset\n@asset()\ndef stock(ctx):\n    """Count inventory."""\n    return {"rows": 17}\n')
                publish_default()
                run_id = str(uuid4())
                assert launch({**nightly, "run_id": run_id})[1]["applied"]
                wait_for(lambda: query("SELECT 1 FROM dgn_runs WHERE run_id=? AND status='failed'", run_id).fetchone(), server, 90)
                assert not marker.exists()
                assert not query("SELECT 1 FROM dgn_node_results n JOIN dgn_runs r ON n.run_id=r.run_id WHERE r.parent_run_id=?", run_id).fetchone()
                print("PASS missing outside input prevents all group work")
                if not postgres:
                    group.write_text(original_group)
                    check.write_text(check.read_text().replace("stock", "orders"))
                    (nodes / "stock.py").unlink()
                    # Drop capacity at the parent verdict, before the retry checks placement.
                    (nodes / "items.py").write_text('''from dagnet.assets import Resources, asset

@asset(resources=Resources(memory="192Mi"))
def items(ctx):
    """Fail with a pinned memory override."""
    raise ValueError("items unavailable")
''')
                    (jobs / "items_job.toml").write_text('name="items_job"\ndescription="Count items"\nselect="items"\n')
                    publish_default()
                    with closing(sqlite3.connect(database)) as writer:
                        writer.execute("""CREATE TRIGGER reduce_capacity AFTER UPDATE OF status ON dgn_runs
                            WHEN NEW.job_key='nightly_job_group' AND NEW.status='failed' BEGIN
                            UPDATE dgn_sandbox_worker_units SET memory_bytes=251658240, live_free_bytes=251658240 WHERE kind='cpu';
                            END""")
                        writer.commit()
                    run_id = str(uuid4())
                    assert launch({**nightly, "run_id": run_id, "resource_overrides": ["memory=256Mi@items"]})[1]["applied"]
                    reason, = wait_for(lambda: query("SELECT status_reason FROM dgn_runs WHERE run_id=? AND status='failed'", run_id).fetchone(), server, 60)
                    assert "no available worker" in reason, reason
                    assert not query("SELECT 1 FROM dgn_runs WHERE rerun_of_run_id=?", run_id).fetchone()
                    assert not query("SELECT 1 FROM dgn_concurrency_slots WHERE run_id=?", run_id).fetchone()
                return
            if group_case == "job_concurrency_limits":
                with (project / "dagnet_project.toml").open("a") as settings:
                    settings.write("\n[job_concurrency_limits]\napi=2\n[targets.local.job_concurrency_limits]\napi=1\n")
                (nodes / "stock.py").write_text(f'''from pathlib import Path
import time
from dagnet.assets import asset

@asset()
def inventory(ctx):
    """Hold the only API slot until the independent job finishes."""
    Path({str(root / "entered")!r}).touch()
    for _ in range(900):
        if Path({str(root / "release")!r}).exists():
            return 1
        time.sleep(.1)
    raise TimeoutError

@asset()
def shipments(ctx):
    """Also require the API slot."""
    assert Path({str(root / "release")!r}).exists()
    return 2

@asset()
def products(ctx):
    """Use the second worker without accessing the API."""
    return 3
''')
                runs = {}
                for key in ("inventory", "shipments", "products"):
                    job_concurrency_limit = "" if key == "products" else "job_concurrency_limits.api=1\n"
                    (jobs / f"{key}_job.toml").write_text(
                        f'name="{key}_job"\ndescription="Count {key}"\nselect="{key}"\n{job_concurrency_limit}'
                    )
                    runs[key] = str(uuid4())
                publish_default()
                for key, run_id in runs.items():
                    response = launch({**manual, "job_key": f"{key}_job", "run_id": run_id, "exclude": []})
                    assert response == (200, {"applied": True, "run_id": run_id}), response
                    if key == "inventory":
                        wait_for((root / "entered").exists, server, 60)
                wait_for(lambda: query("SELECT 1 FROM dgn_runs WHERE run_id=? AND status='success'", runs["products"]).fetchone(), server, 60)
                waiting = query("SELECT status, started_at FROM dgn_runs WHERE run_id=?", runs["shipments"]).fetchone()
                assert waiting == ("queued", None), waiting
                (root / "release").touch()
                wait_for(lambda: query("SELECT 1 FROM dgn_runs WHERE run_id=? AND status='success'", runs["shipments"]).fetchone(), server, 60)
                assert query("SELECT 1 FROM dgn_runs a JOIN dgn_runs b ON a.ended_at <= b.started_at WHERE a.run_id=? AND b.run_id=? AND a.status='success'", runs["inventory"], runs["shipments"]).fetchone()
                print("PASS target job concurrency limit serializes independent jobs while unrelated work proceeds")
                return
            if group_case == "remote":
                publish_default()
                key = account("orders-dispatch", "admin")
                registration = {**registration, "host_id": str(uuid4()), "slots": 1}
                worker = post(sessions, key, registration)
                session = worker["session_id"]
                poll = f"{sessions}/{session}/poll"
                token = worker["session_token"]
                assert launch(manual)[1]["applied"]
                assignment = post(poll, token, update)
                assert assignment.get("run_id") == manual["run_id"], assignment.keys()
                assert assignment["run_token"] not in {key, token}
                owner = query("SELECT worker_instance,sandbox_worker_session_id,snapshot_id FROM dgn_runs WHERE run_id=?", manual["run_id"]).fetchone()
                assert tuple(map(str, owner)) == (assignment["claim_id"], session, assignment["snapshot_id"])
                post(poll, token, update, 401)
                report = {"claim_id": assignment["claim_id"], "run_token": token, "data": ""}
                heartbeat = {**update, "reports": {manual["run_id"]: report}}
                post(poll, token, heartbeat, 401)
                report["run_token"] = assignment["run_token"]
                assert "run_id" not in post(poll, token, heartbeat)
                invoke("admin", "rotate-service-account", "orders-dispatch", "--json")
                post(poll, token, heartbeat, 401)
                with psycopg.connect(postgres) if postgres else closing(sqlite3.connect(database)) as writer:
                    assert writer.execute("UPDATE dgn_sandbox_worker_sessions SET expires_at='2000-01-01T00:00:00.000000Z' WHERE session_id="
                                          + ("%s" if postgres else "?"), (session,)).rowcount == 1
                    writer.commit()
                row = wait_for(lambda: query("SELECT status,worker_instance,sandbox_worker_session_id FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", manual["run_id"]).fetchone(), server, 45)
                assert row == ("failed", None, None), row
                assert not query("SELECT 1 FROM dgn_write_claims WHERE run_id=?", manual["run_id"]).fetchone()
                assert not query("SELECT 1 FROM dgn_concurrency_slots WHERE run_id=?", manual["run_id"]).fetchone()
                replacement = post(sessions, account("orders-rejoin", "admin"), registration)
                assert "run_id" not in post(f"{sessions}/{replacement['session_id']}/poll", replacement["session_token"], update)
                post(f"{sessions}/{replacement['session_id']}/poll", replacement["session_token"], heartbeat, 401)
                print("PASS published remote claim, revocation, expiry and rejoin without replay")
                worker_file = root / "worker.toml"
                worker_file.write_text(f'''[sandbox_worker]
server = "{origin}"
location = "orders"
target = "local"
slots = 1
host_id = "{uuid4()}"
''')
                (nodes / "items.py").write_text(f'''import os
from pathlib import Path
from dagnet.assets import Resources, asset

@asset(tags=["daily"], cache=True, resources=Resources(cpu=1))
def items(ctx):
    """Count items on the remote host."""
    assert not {{{API_KEY_ENV!r}, "DAGNET_CONTROL_DATABASE_URL"}}.intersection(os.environ)
    assert ctx.resources.cpu == 1 and os.getenv("OMP_NUM_THREADS") == "1"
    print("counted remote items")
    Path({str(root / "remote-result")!r}).touch()
    return 17

@asset(tags=["daily"], cache=True, depends_on=items)
def total(ctx):
    # The read evidence must span multiple worker polls, including on reuse.
    for size in range(1, 701):
        assert len(ctx.results_of(items, limit=size)) == 1
    return ctx.result_of(items).payload + 1

@asset(tags=["daily"], resources=Resources(cpu=1))
def pending(ctx):
    """Record whether a stopped supervisor leaves a child behind."""
    import subprocess
    import sys
    import time
    subprocess.Popen([sys.executable, "-c", "import time; time.sleep(30)"], start_new_session=sys.platform == "linux")
    marker = Path({str(root / "working")!r})
    for _ in range(300):
        marker.touch()
        time.sleep(.1)
    return 1
''')
                scheduled.write_text(scheduled.read_text() + "\n[settings]\nreuse = true\n")
                publish_default()
                route = "/api/control/runs/plan"
                preview = {**manual, "select": ["asset:total"], "exclude": []}
                before = launch(preview, route)[1]
                assert before["inputs"]["asset:total"] == {"asset:items": "outside"}
                assert before["reuse"]["asset:total"]["outcome"] == "unknown_until_run"
                suppressed = {**preview, "no_job_settings": True}
                assert launch(suppressed, route)[1]["reuse"]["asset:total"]["outcome"] == "build"
                run_id = str(uuid4())
                post(sessions, account("orders-capacity", "admin"), {**registration, "host_id": str(uuid4()), "devices": [{**device, "unit_id": "cpu", "kind": "cpu"}]})
                assert launch({**manual, "run_id": run_id, "select": ["asset:items", "asset:total"], "exclude": []})[1]["applied"]
                assert "run_id" not in post(f"{sessions}/{replacement['session_id']}/poll", replacement["session_token"], update)
                env[API_KEY_ENV] = account("orders-execute", "admin")
                worker_dir = root / "worker"
                worker_dir.mkdir()
                shared = worker_dir / ".dagnet/snapshots"
                shared.mkdir(parents=True)
                (shared / "shared.py").write_bytes(b"pass")
                supervisor, log = start("sandbox-worker", "serve", "--config", str(worker_file), cwd=worker_dir)
                del env[API_KEY_ENV]
                wait_for(lambda: "enrolled" in log.read_text(), supervisor)
                assert str(shared) in log.read_text() and "4 logical bytes" in log.read_text()
                assert (shared / "shared.py").read_bytes() == b"pass"
                row = wait_for(lambda: query("SELECT status FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", run_id).fetchone(), supervisor, 60)
                events = read(f"/runs/{run_id}/events")
                assert row == ("success",) and (root / "remote-result").exists(), (row, events, log.read_text())
                (manifest,) = (worker_dir / ".dagnet/worker-snapshots").glob("*/*/*.blobs")
                old = time.time() - 8 * 86400
                os.utime(manifest, (old, old))
                assert "counted remote items" not in invoke("logs", run_id, *scope)
                detail = invoke("runs", "show", run_id, *scope)
                assert "Run output incomplete" in detail and "remote worker" in detail, detail
                assert {"node_resource_leased", "node_resource_released"} <= {event["event_type"] for event in events}, events
                assert not db.execute("SELECT 1 FROM dgn_node_resource_leases").fetchone()
                print("PASS installed sandbox worker, frozen inputs, CPU placement and release")
                estimate = launch({**suppressed, "reuse": True}, route)[1]["reuse"]["asset:total"]
                assert estimate["outcome"] == "likely_reuse" and estimate["source_run_id"] == run_id, estimate
                for selection in (["asset:items", "asset:total"], ["asset:total"]):
                    again = str(uuid4())
                    explicit = len(selection) == 1
                    assert launch({**manual, "run_id": again, "select": selection, "exclude": [], "reuse": explicit, "no_job_settings": explicit})[1]["applied"]
                    row = wait_for(lambda: query("SELECT status FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", again).fetchone(), supervisor, 60)
                    events = read(f"/runs/{again}/events")
                    assert row == ("success",), (row, events)
                    assert not {"node_started", "node_resource_leased"}.intersection(e["event_type"] for e in events), events
                    results = [e for e in events if e["event_type"] == "node_result"]
                    assert [e["node_key"] for e in results] == selection, events
                    assert all(e["outcome"] == "reused" and e["source_run_id"] == run_id and e["reuse_reason"] == ("--reuse" if explicit else "job") for e in results), results
                    assert results[-1]["inputs"]["items"]["source_run_id"] == run_id
                    assert len(results[-1]["inputs"]) == 701
                    assert all(item["source_run_id"] == run_id for item in results[-1]["inputs"].values())
                print("PASS remote reuse and outside input identify the original run without another lease")
                assert manifest.stat().st_mtime > old + 86400
                assert launch(nightly)[1]["applied"]
                group = wait_for(lambda: query("SELECT status FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", nightly["run_id"]).fetchone(), supervisor, 60)
                assert group == ("success",), (group, log.read_text())
                assert query("SELECT COUNT(*) FROM dgn_runs WHERE parent_run_id=? AND status='success'", nightly["run_id"]).fetchone() == (2,)
                print("PASS remote-only group completed both members in one slot")
                marker = root / "working"

                def live_processes():
                    rows = subprocess.check_output(["ps", "-eo", "pid=,ppid=,state="], text=True)
                    return {int(pid): int(parent) for pid, parent, state in map(str.split, rows.splitlines()) if state != "Z"}

                for cancel in (True, False):
                    run_id = str(uuid4())
                    marker.unlink(missing_ok=True)
                    code, response = launch({**manual, "run_id": run_id, "select": ["asset:pending"], "exclude": []})
                    assert code == 200 and response["applied"], response
                    wait_for(marker.exists, supervisor)
                    if sys.platform == "linux":
                        live = live_processes()
                        tree = {supervisor.pid}
                        while children := {pid for pid, parent in live.items() if parent in tree} - tree:
                            tree.update(children)
                        tree.remove(supervisor.pid)
                        assert len(tree) >= 3, tree
                    if cancel:
                        assert launch({"event_id": str(uuid4()), "run_id": run_id, "reason": "Stop pending job"}, "/api/control/runs/cancel")[0] == 200
                    else:
                        supervisor.kill()
                        supervisor.wait(timeout=5)
                    if sys.platform == "linux":
                        wait_for(lambda: tree.isdisjoint(live_processes()), server, 5)
                    else:
                        time.sleep(2)
                    marker.unlink(missing_ok=True)
                    time.sleep(.5)
                    assert not marker.exists(), ("orphaned child", cancel)
                    row = wait_for(lambda: query("SELECT status FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", run_id).fetchone(), server, 50)
                    assert row == ("cancelled" if cancel else "failed",), row
                    assert "Run output incomplete" in invoke("runs", "show", run_id, *scope)
                    assert not db.execute("SELECT 1 FROM dgn_node_resource_leases").fetchone()
                print("PASS cancellation and supervisor loss stop work and release capacity")
                (nodes / "devices.py").write_text(f'''import os
import time
from pathlib import Path
from dagnet.assets import Resources, asset

@asset(tags=["devices"], resources=Resources(gpu=1))
def images(ctx):
    """Process product images."""
    assert os.environ["CUDA_VISIBLE_DEVICES"] == "GPU-orders"
    return 3

@asset(tags=["devices"], resources=Resources(extra={{"fpga":1}}))
def inventory(ctx):
    """Read inventory on the board."""
    assert os.environ["BOARD"] == "board"
    marker = Path({str(root / "board-active")!r})
    marker.touch()
    if (marker.parent / "stall-probe").exists():
        for _ in range(600):
            marker.touch()
            time.sleep(.1)
    return 5
''')
                for name, selection in [("packed", "tag:devices"), ("pictures", "images"), ("stock", "inventory")]:
                    (jobs / f"{name}.toml").write_text(f'name = "{name}"\ndescription = "Build {name}."\nselect = "{selection}"\n')
                (project / "orchestration/job_groups/split.toml").write_text('name = "split"\ndescription = "Run on separate hosts."\njobs = ["pictures", "stock"]\n')
                publish_default()
                hardware = root / "hardware"
                hardware.mkdir(mode=0o700)
                (hardware / "board.py").write_text('''import time
from pathlib import Path
from dagnet.hardware import BoundEnvironment, LeaseBinder, ResourceProbe, ResourceUnit
root = Path(__file__).parent.parent
class Board(ResourceProbe):
    kind = "fpga"
    def probe(self):
        if (root / "stall-probe").exists() and (root / "board-active").exists():
            (root / "probing").touch()
            time.sleep(33)
        return [ResourceUnit(unit_id="board", kind=self.kind)]
class Binder(LeaseBinder):
    kind = "fpga"
    def bind(self, lease):
        if (root / "stall-bind").exists():
            (root / "binding").touch()
            time.sleep(33)
        return BoundEnvironment(env={"BOARD": lease.unit_id})
    def cleanup(self, lease):
        pass
''')
                (hardware / "board.py").chmod(0o600)
                hosts = {"stock": str(uuid4()), "pictures": str(uuid4())}
                workers = {}
                copies = {}
                for name, host_id in hosts.items():
                    directory = root / name
                    directory.mkdir()
                    config_text = worker_file.read_text().split("host_id =")[0] + f'host_id = "{host_id}"\n'
                    driver = directory / "nvidia-smi"
                    driver.write_text("#!/bin/sh\n" + ("echo '0, GPU-orders, local, 4096, 3072'\n" if name == "pictures" else "exit 0\n"))
                    driver.chmod(0o700)
                    if name == "stock":
                        config_text += f'[hardware]\npaths = [{json.dumps(str(hardware))}]\n'
                    (directory / "worker.toml").write_text(config_text)
                    env[API_KEY_ENV] = account(f"orders-{name}", "admin")
                    env["PATH"] = str(directory) + os.pathsep + os.environ["PATH"]
                    owner = uuid5(UUID(host_id), f"{origin}\0orders\0local")
                    cache = worker_dir / ".dagnet/worker-snapshots" / str(owner)
                    (cache / "blobs").mkdir(parents=True)
                    stale = cache / str(location) / str(uuid4())
                    stale.mkdir(parents=True)
                    stale.with_suffix(".blobs").touch()
                    os.utime(stale.with_suffix(".blobs"), (old, old))
                    fresh = stale.with_name(str(uuid4()))
                    fresh.mkdir()
                    fresh.with_suffix(".blobs").touch()
                    worker, log = start("sandbox-worker", "serve", "--config", str(directory / "worker.toml"), cwd=worker_dir)
                    workers[name] = worker
                    del env[API_KEY_ENV]
                    env["PATH"] = os.environ["PATH"]
                    wait_for(lambda: "enrolled" in log.read_text(), worker)
                    wait_for(lambda: not stale.exists(), worker)
                    assert fresh.is_dir() and all(copy.is_dir() for copy in copies.values())
                    copies[name] = fresh
                    os.utime(fresh.with_suffix(".blobs"), (old, old))
                assert (root / "remote-result").exists() and (shared / "shared.py").exists()
                packed = {**manual, "run_id": str(uuid4()), "job_key": "packed", "exclude": []}
                code, plan = launch(packed, "/api/control/runs/plan")
                assert code == 200 and plan.get("unplaceable") == ["job:packed"], plan
                reason = plan["unplaceable_reasons"]["job:packed"]
                assert all(word in reason for word in ("asset:images", "gpu", "asset:inventory", "fpga", "No single host", "member jobs")), reason
                code, refused = launch(packed)
                assert code == 409 and refused["error"] == reason, refused
                assert not query("SELECT 1 FROM dgn_runs WHERE run_id=?", packed["run_id"]).fetchone()
                split = {**packed, "run_id": str(uuid4()), "job_key": "split"}
                assert not launch(split, "/api/control/runs/plan")[1].get("unplaceable_reasons")
                assert launch(split)[1]["applied"]
                group = wait_for(lambda: query("SELECT status FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", split["run_id"]).fetchone(), server, 60)
                assert group == ("success",), (group, log.read_text())
                members = query("SELECT job_key,run_id FROM dgn_runs WHERE parent_run_id=?", split["run_id"]).fetchall()
                assert {name for name, _ in members} == hosts.keys(), members
                for name, member in members:
                    events = read(f"/runs/{member}/events")
                    assert [event["host_id"] for event in events if event["event_type"] == "node_resource_leased"] == [hosts[name]], events
                assert not db.execute("SELECT 1 FROM dgn_node_resource_leases").fetchone()
                print("PASS Plan matches enqueue and split jobs run on separate hosts")
                board = {**device, "unit_id": "board", "kind": "fpga"}

                def lose_combined_host(key):
                    combined = post(sessions, key, {**registration, "host_id": str(uuid4()), "devices": [device, board]})
                    run_id = str(uuid4())
                    assert launch({**packed, "run_id": run_id})[1]["applied"]
                    # The sole capable host disappears after enqueue but before its first poll.
                    with psycopg.connect(postgres) if postgres else closing(sqlite3.connect(database)) as writer:
                        writer.execute("UPDATE dgn_sandbox_worker_sessions SET expires_at=last_seen_at WHERE session_id="
                                       + ("%s" if postgres else "?"), (combined["session_id"],))
                        writer.commit()
                    row = wait_for(lambda: query("SELECT status,claimed_at FROM dgn_runs WHERE run_id=? AND (ended_at IS NOT NULL OR claimed_at IS NOT NULL)", run_id).fetchone(), server)
                    events = read(f"/runs/{run_id}/events")
                    assert row == ("failed", None) and "unplaceable" in json.dumps(events), (row, events)
                    assert not any(event["event_type"] == "run_claimed" for event in events)

                lose_combined_host(account("orders-combined", "admin"))
                print("PASS lost combined host fails without a placement timeout")
                active = root / "board-active"
                for stall, signal in [("probe", "probing"), ("bind", "binding")]:
                    active.unlink(missing_ok=True)
                    switch = root / f"stall-{stall}"
                    switch.touch()
                    if stall == "bind":
                        env[API_KEY_ENV] = account("orders-restart", "admin")
                        workers["stock"], log = start("sandbox-worker", "serve", "--config", str(root / "stock/worker.toml"), cwd=worker_dir)
                        del env[API_KEY_ENV]
                        wait_for(lambda: "enrolled" in log.read_text(), workers["stock"])
                        wait_for(lambda: not copies["stock"].exists(), workers["stock"])
                        assert copies["pictures"].is_dir()
                    run_id = str(uuid4())
                    assert launch({**packed, "job_key": "stock", "run_id": run_id})[1]["applied"]
                    wait_for((root / signal).exists, workers["stock"])
                    assert active.exists() == (stall == "probe")
                    time.sleep(28)
                    active.unlink(missing_ok=True)
                    assert workers["stock"].wait(timeout=12) != 0
                    assert not active.exists(), ("work continued beyond heartbeat deadline", stall)
                    row = wait_for(lambda: query("SELECT status FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", run_id).fetchone(), server)
                    assert row == ("failed",) and not db.execute("SELECT 1 FROM dgn_node_resource_leases").fetchone(), row
                    switch.unlink()
                print("PASS stalled refresh stops active work and late binding never starts work")
                stop(workers["pictures"])
                stop(server)
                config.write_text(launched)
                env["PATH"] = str(root / "pictures") + os.pathsep + os.environ["PATH"]
                server, _ = start("server", "--config", str(config))
                wait_for(lambda: serving(origin), server)
                wait_for(lambda: query("SELECT 1 FROM dgn_sandbox_worker_sessions JOIN dgn_sandbox_worker_units USING(session_id) WHERE principal_id IS NULL AND kind='gpu'").fetchone(), server)
                # Prove the new scheduler holds the lease before registering short-lived hosts.
                gpu_run = str(uuid4())
                assert launch({**packed, "job_key": "pictures", "run_id": gpu_run})[1]["applied"]
                assert wait_for(lambda: query("SELECT status FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", gpu_run).fetchone(), server, 60) == ("success",)
                key = account("orders-mixed", "admin")
                post(sessions, key, {**registration, "host_id": str(uuid4()), "devices": [board]})
                # Neither remote host polls. The built-in GPU worker gets the first turn.
                lose_combined_host(key)
                print("PASS built-in GPU worker never claims a job requiring a remote board")
                return
            if group_case == "browser":
                nested = jobs / "billing/close"
                nested.mkdir(parents=True)
                source = nodes / "billing.py"
                source.write_text('''from dagnet.assets import asset

@asset(tags=["daily"])
def invoices(ctx):
    """Check the order number."""
    raise ValueError("Missing order number")
''')
                group = project / "orchestration/job_groups/nightly_job_group.toml"
                members = ["orders_only_job"]
                for key, folder in [("items", nested.parent), ("payments", nested), ("returns", nested)]:
                    with source.open("a") as module:
                        module.write(f'\n@asset()\ndef {key}(ctx):\n    """Count {key}."""\n    return 1\n')
                    members.append(f"{key}_job")
                    (folder / f"{key}_job.toml").write_text(
                        f'name = "{key}_job"\ndescription = "Count {key}."\nselect = "{key}"\n'
                    )
                group.write_text(group.read_text().split("jobs =")[0] + f"jobs = {json.dumps(members)}\n")
                for i in range(4):
                    source.write_text(source.read_text() + f"\n# Revision {i}\n")
                    publish_default()
                    invoke("publish", "--snapshot", "review", *scope)
                assert launch({**manual, "select": ["asset:invoices"], "exclude": []})[1]["applied"]
                wait_for(lambda: query("SELECT status FROM dgn_runs WHERE run_id=?", manual["run_id"]).fetchone() == ("failed",), server, 90)
                # Two real cursor pages without running a hundred separate workers.
                with psycopg.connect(postgres) if postgres else closing(sqlite3.connect(database)) as writer:
                    columns = [column[0] for column in writer.execute("SELECT * FROM dgn_runs LIMIT 0").description]
                    marker = "%s" if postgres else "?"
                    fields = {"run_id": marker, "root_run_id": marker, "queued_at": "'2020-01-01T00:00:00.000000Z'"}
                    select = ",".join(fields.get(column, column) for column in columns)
                    for _ in range(99):
                        prior = str(uuid4())
                        writer.execute(f"INSERT INTO dgn_runs SELECT {select} FROM dgn_runs WHERE run_id={marker}",
                                       (prior, prior, manual["run_id"]))
                    writer.commit()
                source.write_text(source.read_text() + "\n# Final revision\n")
                subprocess.run(
                    ["npx", "playwright", "test", "--project=real", "--trace=retain-on-failure", "real/dagnet-installed.spec.ts"],
                    check=True,
                    env={**os.environ, "UI_URL": origin, "FAILED_RUN": manual["run_id"],
                         "STATEMENTS": str(root / "statements.jsonl"), "SERVER_PID": str(server.pid),
                         "PUBLISH": json.dumps([str(executable), "publish", "--snapshot", "review", *scope]),
                         "PROJECT": str(project), "DGN_HOME": directory},
                )
                return
            if group_case == "placement":
                (nodes / "items.py").write_text(f'''import os
from pathlib import Path
from dagnet.assets import Resources, asset
threads = os.getenv("OMP_NUM_THREADS")

@asset(tags=["daily"], resources=Resources(cpu=1, memory="192Mi"))
def items(ctx):
    """Count items with one CPU."""
    assert threads == os.getenv("POLARS_MAX_THREADS") == "1"
    assert ctx.resources.cpu == 1 and ctx.resources.memory == 256 << 20
    Path({str(root / "placed")!r}).touch()
    import time
    for _ in range(900):
        if Path({str(root / "resume")!r}).exists():
            return 17
        time.sleep(.1)
    raise TimeoutError

@asset(tags=["daily"], resources=Resources(memory="128Mi"))
def oversized(ctx):
    """Exceed the lease in a descendant."""
    import subprocess, sys
    subprocess.run([sys.executable, "-c", "import time; data = bytearray(160 << 20); time.sleep(15)"], check=True)
    return 1

@asset(tags=["daily"], resources=Resources(memory="128Mi"))
def shutdown(ctx):
    """Exceed the limit after returning a result but before child exit."""
    import atexit, time
    @atexit.register
    def allocate():
        data = bytearray(150 << 20)
        time.sleep(3)
    return 17

@asset(tags=["daily"], resources=Resources(cpu=1))
def delayed(ctx):
    """Complete after the supervisor's lease expires."""
    import time
    Path({str(root / "started")!r}).touch()
    for _ in range(300):
        if Path({str(root / "finish")!r}).exists():
            return 3
        time.sleep(.1)
    raise TimeoutError
''')
                (jobs / "inventory_job.toml").write_text(scheduled.read_text().replace("orders_job", "inventory_job"))
                with scheduled.open("a") as job:
                    job.write('\n[settings]\nresources = ["memory=224Mi@items"]\n')
                with (project / "dagnet_project.toml").open("a") as config_file:
                    config_file.write('\n[resource_profiles.batch]\nmemory = "256Mi"\n')
                publish_default()
                request = {**manual, "select": ["asset:items"], "exclude": []}
                route = "/api/control/runs/plan"
                assert launch(request, route)[1]["resources"]["asset:items"]["memory"] == "224Mi"
                assert launch({**request, "no_job_settings": True}, route)[1]["resources"]["asset:items"]["memory"] == "192Mi"
                code, rejection = launch({**request, "resolved_resources": {"asset:items": {"cpu": 1}}})
                assert code == 422 and "resolved_resources" in rejection, rejection
                for value in ("unknown", "cpu=999999", "memory=256Mi@delayed", "gpu=1,memory=256Mi"):
                    assert launch({**request, "resource_overrides": [value]})[0] >= 400, value
                assert not query("SELECT 1 FROM dgn_runs WHERE run_id=?", request["run_id"]).fetchone()
                request["resource_overrides"] = ["batch@tag:daily"]
                change = launch(request, route)[1]["resource_overrides"]["asset:items"]
                assert change["before"]["memory"] == "192Mi" and change["after"]["memory"] == "256Mi", change
                assert [v["value"] for v in change["applied"]] == ["memory=224Mi@items", "batch@tag:daily"]
                assert launch(request) == (200, {"applied": True, "run_id": manual["run_id"]})
                wait_for((root / "placed").exists, server, 60)
                pinned = query("SELECT request_json FROM dgn_runs WHERE run_id=?", request["run_id"]).fetchone()[0]
                if isinstance(pinned, str):
                    pinned = json.loads(pinned)
                assert pinned["resolved_resources"] == {"asset:items": change["after"]}
                large = {**manual, "job_key": "inventory_job", "run_id": str(uuid4()), "select": ["asset:oversized"], "exclude": []}
                assert launch(large)[0] == 200
                row = wait_for(lambda: query("SELECT status FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", large["run_id"]).fetchone(), server, 60)
                events = read(f"/runs/{large['run_id']}/events")
                failure = next((event for event in events if event.get("reason") == "memory_limit_exceeded"), None)
                assert row == ("failed",) and failure, (row, events)
                assert failure["leased_bytes"] == 128 << 20, failure
                if sys.platform == "win32":
                    assert failure["used_bytes"] > 0 and failure["used_bytes"] % 4096 == 0, failure
                else:
                    assert failure["used_bytes"] >= failure["leased_bytes"], failure
                assert db.execute("SELECT node_key FROM dgn_node_resource_leases").fetchall() == [("asset:items",)]
                # A live lease alone cannot keep the run monitor from declaring the worker lost.
                beat = query("SELECT last_heartbeat_at FROM dgn_runs WHERE run_id=?", manual["run_id"]).fetchone()[0]
                wait_for(lambda: query("SELECT 1 FROM dgn_runs WHERE run_id=? AND status='running' AND last_heartbeat_at>?", manual["run_id"], beat).fetchone(), server, 30)
                (root / "resume").touch()
                run_id = manual["run_id"]
                row = wait_for(lambda: query("SELECT status FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", run_id).fetchone(), server, 60)
                events = read(f"/runs/{run_id}/events")
                assert row == ("success",) and (root / "placed").exists(), (row, events)
                assert not db.execute("SELECT 1 FROM dgn_node_resource_leases").fetchone()
                assert not db.execute("SELECT 1 FROM dgn_node_resource_waits").fetchone()
                assert {"node_resource_leased", "node_resource_released"} <= {event["event_type"] for event in events}, events
                manual["no_job_settings"] = True
                late = {**manual, "run_id": str(uuid4()), "select": ["asset:delayed"], "exclude": []}
                assert launch(late)[0] == 200
                wait_for((root / "started").exists, server, 60)
                with psycopg.connect(postgres) if postgres else closing(sqlite3.connect(database)) as writer:
                    assert writer.execute("UPDATE dgn_node_resource_leases SET expires_at='2000-01-01T00:00:00.000000Z'").rowcount == 1
                    writer.commit()
                (root / "finish").touch()
                row = wait_for(lambda: query("SELECT status FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", late["run_id"]).fetchone(), server, 60)
                events = read(f"/runs/{late['run_id']}/events")
                assert row == ("failed",) and not any(e.get("outcome") == "success" for e in events), events
                assert [e["event_type"] for e in events if e["event_type"].startswith("node_resource_")] == ["node_resource_leased", "node_resource_expired"], events
                assert not db.execute("SELECT 1 FROM dgn_node_resource_leases").fetchone()
                shutdown = {**manual, "run_id": str(uuid4()), "select": ["asset:shutdown"], "exclude": []}
                assert launch(shutdown)[0] == 200
                row = wait_for(lambda: query("SELECT status FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", shutdown["run_id"]).fetchone(), server, 60)
                events = read(f"/runs/{shutdown['run_id']}/events")
                assert row == ("failed",) and any(e.get("reason") == "memory_limit_exceeded" for e in events), events
                assert list(root.rglob("items/v=*/_manifest.json"))
                assert list(root.rglob("shutdown/v=*/_VERSION.json"))
                assert not list(root.rglob("shutdown/v=*/_manifest.json"))
                assert not list(root.rglob("delayed/v=*/_manifest.json"))
                print("PASS CPU and memory leases, child environment, release and late-result fencing")
                return
            if group_case == "inventory":
                # Seed remote inventory until the remote worker protocol is available.
                elsewhere = json.loads(invoke("admin", "create-location", "products", "--json"))["location_id"]
                writer = cleanup.enter_context(psycopg.connect(postgres) if postgres else sqlite3.connect(database))
                remote = str(uuid4())
                for site, target, host in [(location, "local", remote), (elsewhere, "local", str(uuid4())), (location, "other", str(uuid4()))]:
                    session = str(uuid4())
                    sql = "INSERT INTO dgn_sandbox_worker_sessions (session_id,principal_id,location_id,target,host_id,enforcement,last_seen_at,expires_at) SELECT ?,?,?,?,?,'admission',last_seen_at,expires_at FROM dgn_sandbox_worker_sessions WHERE location_id IS NULL"
                    writer.execute(sql.replace("?", "%s") if postgres else sql, (session, person, site, target, host))
                    for card in ("first", "second"):
                        sql = "INSERT INTO dgn_sandbox_worker_units VALUES(?,?,'gpu',1000000,FALSE,8589934592,0,?)"
                        writer.execute(sql.replace("?", "%s") if postgres else sql, (session, card, json.dumps({"model": card})))
                writer.commit()
                with urlopen(Request(capacity, headers=headers), timeout=5) as reply:
                    assert {unit["host_id"] for unit in json.load(reply)} == {board["host_id"], remote}
                marker = root / "executed"
                declarations = {
                    "busy": 'gpu=1, gpu_memory="8Gi", selector={"gpu.model":["first"]}',
                    "fraction": 'gpu=0.5, gpu_memory="8Gi"',
                    "mixed": 'gpu=1.5, gpu_memory="2Gi"',
                    "percentage": 'gpu=0.125, gpu_memory="2Gi"',
                    "unaligned": 'gpu=0.25, gpu_memory="1025Ki"',
                    "large": 'gpu=1, gpu_memory="9Gi"',
                    "split": 'gpu=1, selector={"gpu.model":["first"]}, extra={"fpga":0.123457}',
                    "wrong_model": 'gpu=1, selector={"gpu.model":["third"]}',
                    "inline": 'extra={"fpga":0.123457}',
                    "over": 'extra={"fpga":0.123458}',
                }
                requests = {key: f"Resources({args})" for key, args in declarations.items()}
                requests["profile"] = '"board"'
                with (nodes / "inventory.py").open("w") as fixture:
                    fixture.write('from pathlib import Path\nfrom dagnet.assets import Resources, asset\n')
                    for key, request in requests.items():
                        fixture.write(f'''
@asset(tags=["daily"], resources={request})
def {key}(ctx):
    """Check inventory."""
    Path({str(marker)!r}).touch()
    return 1
''')
                invalid = nodes / "uncapped.py"
                invalid.write_text('from dagnet.assets import Resources, asset\n@asset(resources=Resources(gpu=0.5))\ndef uncapped(ctx):\n    """Missing memory."""\n    return 1\n')
                uncapped = run("plan", "--json")
                assert uncapped.returncode and "requires gpu_memory" in uncapped.stderr, uncapped
                invalid.unlink()
                unknown = run("plan", "--json")
                assert unknown.returncode and "Unknown resource profile for profile: board" in unknown.stderr, unknown
                with (project / "dagnet_project.toml").open("a") as settings:
                    settings.write('\n[resource_profiles.board]\nextra = {fpga=0.123457}\n')
                publish_default()
                route = "/api/control/runs/plan"
                assert launch(manual, route, as_user="guest")[0] == 403
                status, plan = launch(manual, route)
                assert status == 200 and plan["unplaceable"] == ["asset:fraction", "asset:large", "asset:mixed", "asset:over", "asset:percentage", "asset:split", "asset:unaligned", "asset:wrong_model"], plan
                reasons = plan["unplaceable_reasons"]
                assert sorted(reasons) == plan["unplaceable"] and all(reasons.values()), plan
                assert "one GPU" in reasons["asset:mixed"] and "whole percentage" in reasons["asset:percentage"], reasons
                assert "MiB" in reasons["asset:unaligned"] and "gpu=1" in reasons["asset:fraction"], reasons
                assert plan["resources"]["asset:profile"] == plan["resources"]["asset:inline"] == {"extra": {"fpga": 0.123457}}
                assert "asset:busy" in plan["resources"]
                assert launch(manual)[0] == 409
                assert not db.execute("SELECT 1 FROM dgn_runs").fetchone() and not marker.exists()
                status, narrow = launch({**manual, "select": ["asset:orders", "asset:busy"], "exclude": ["asset:busy"]}, route)
                assert narrow["selection"] == ["asset:orders", "check:counted"], narrow
                assert status == 200 and not narrow.get("resources") and not narrow.get("unplaceable") and "unplaceable_reasons" not in narrow, narrow
                print("PASS scoped inventory, physical placement and refusal before enqueue")
                (nodes / "devices.py").write_text(f'''import os
from pathlib import Path
from dagnet.assets import Resources, asset
devices = os.getenv("CUDA_VISIBLE_DEVICES")
board = os.getenv("BOARD")

@asset(tags=["daily"], resources=Resources(gpu=2, gpu_memory="1Gi", extra={{"fpga":0.123457}}))
def packed(ctx):
    """Use both local GPUs and the board."""
    assert devices == "GPU-left,GPU-right" and board == "board"
    assert ctx.resources.gpu == 2 and ctx.resources.gpu_memory == 1 << 30
    assert ctx.resources.extra == {{"fpga": 0.123457}} and ctx.resources.cpu == 0
    return 7

@asset(tags=["daily"], resources=Resources(extra={{"fpga":0.1}}))
def rejected(ctx):
    """Never start when binding fails."""
    Path({str(marker)!r}).touch()
    return 1

@asset(tags=["daily"], resources=Resources(extra={{"fpga":0.11}}))
def reset(ctx):
    """Do not publish if cleanup fails."""
    return 2

@asset(tags=["daily"], resources=Resources(extra={{"fpga":0.115}}))
def skipped_reset(ctx):
    """Check the board reset even when no payload was produced."""
    return ctx.skip(reason="empty")

@asset(tags=["daily"], resources=Resources(cpu=1, extra={{"fpga":0.105}}))
def empty(ctx):
    """Return the board without publishing a result."""
    assert os.environ["OMP_NUM_THREADS"] == os.environ["POLARS_MAX_THREADS"] == "1"
    return ctx.skip(reason="empty")

@asset(tags=["daily"], resources=Resources(cpu=1, extra={{"fpga":0.08}}))
def omp(ctx):
    """Reject a conflicting OpenMP binding."""
    Path({str(marker)!r}).touch()
    return 1

@asset(tags=["daily"], resources=Resources(cpu=1, extra={{"fpga":0.085}}))
def polars(ctx):
    """Reject a conflicting Polars binding."""
    Path({str(marker)!r}).touch()
    return 1

@asset(tags=["daily"], resources=Resources(extra={{"fpga":0.09}}))
def invalid(ctx):
    """Reject malformed device environments before launch."""
    Path({str(marker)!r}).touch()
    return 4

@asset(tags=["daily"], resources=Resources(extra={{"fpga":0.12}}))
def interrupted(ctx):
    """Hold the board until cancellation."""
    import time
    Path({str(root / 'running')!r}).touch()
    time.sleep(120)
    return 5
''')
                publish_default()
                for name, amount, expected in [
                    ("invalid", 90000, "failed"),
                    ("rejected", 100000, "failed"),
                    ("reset", 110000, "failed"),
                    ("skipped_reset", 115000, "failed"),
                    ("omp", 80000, "failed"),
                    ("polars", 85000, "failed"),
                    ("empty", 105000, "success"),
                    ("interrupted", 120000, "cancelled"),
                    ("packed", 123457, "success"),
                ]:
                    run_id = str(uuid4())
                    assert launch({**manual, "run_id": run_id, "select": [f"asset:{name}"], "exclude": []})[0] == 200
                    if name == "interrupted":
                        wait_for((root / "running").exists, server, 60)
                        assert not (hardware / str(amount)).exists()
                        assert launch({"event_id": str(uuid4()), "run_id": run_id, "reason": "Stop device job"}, "/api/control/runs/cancel")[0] == 200
                    row = wait_for(lambda: query("SELECT status FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", run_id).fetchone(), server, 60)
                    events = read(f"/runs/{run_id}/events")
                    assert row == (expected,), (name, row, events, (root / "server.log").read_text()[-1200:])
                    if name in ("omp", "polars", "invalid", "rejected"):
                        assert not any(e["event_type"] == "node_started" for e in events), events
                    if name in ("rejected", "invalid"):
                        assert f"Device binding failed for asset:{name}" in json.dumps(events), events
                    if name in ("invalid", "reset", "skipped_reset"):
                        assert f"Device cleanup failed for asset:{name}" in json.dumps(events), events
                        assert "cannot reset board" not in json.dumps(events)
                        assert query("SELECT status FROM dgn_run_nodes WHERE run_id=? AND node_key=?", run_id, f"asset:{name}").fetchone() == ("failed",), events
                    if name == "empty":
                        assert [e["reason"] for e in events if e["event_type"] == "node_resource_released"] == ["skipped", "skipped"], events
                    assert (hardware / str(amount)).exists() and not marker.exists()
                    assert not db.execute("SELECT 1 FROM dgn_node_resource_leases").fetchone()
                    assert bool(list(root.rglob(f"{name}/v=*/_manifest.json"))) == (name == "packed")
                    if name == "packed":
                        for kind in ("node_resource_leased", "node_resource_released"):
                            assert {e["unit_id"] for e in events if e["event_type"] == kind} == {"GPU-left", "GPU-right", "board"}
                print("PASS device binding before imports, cleanup and failed publication fencing")
                return
            producer = nodes / "orders.py"
            original = producer.read_text()
            consumer = nodes / "verify.py"
            seen = root / "seen"
            gate = root / "continue"
            started = root / "started"
            verify = consumer.read_text()
            outcome = "return count == 17"
            if group_case == "retry":
                verify = verify.replace("    count =", f'''    import os, time
    if not os.path.exists({str(started)!r}):
        with open({str(started)!r}, 'w'): pass
        time.sleep(120)
    count =''')
            if group_case == "warm":
                # This check passes only if it reads the unrelated build.
                outcome = "return count == 99"
            if group_case in {"asset", "resources"}:
                spec = jobs / "counted_job.toml"
                spec.write_text(spec.read_text().replace("check:counted", "asset:counted"))
                verify = verify.replace("from dagnet.checks import check", "from dagnet.assets import asset").replace("@check(", "@asset(")
                outcome = "return count + 1"
            consumer.write_text(verify.replace("return count == 17", f"with open({str(seen)!r}, 'w') as f: print(count, file=f)\n    {outcome}"))
            if group_case == "selection":
                (nodes / "returns.py").write_text('from dagnet.assets import asset\n@asset()\ndef returns(ctx):\n    """Count returns."""\n    return 3\n')
                spec = jobs / "orders_only_job.toml"
                first = spec.read_text()
                spec.write_text(first.replace('select = "orders"', 'select = "orders returns"'))
            if group_case == "between":
                producer.write_text(original.replace("    return ctx.result", f'''    import os, time
    with open({str(started)!r}, 'w'): pass
    for _ in range(600):
        if os.path.exists({str(gate)!r}): break
        time.sleep(0.1)
    else: raise TimeoutError('publication did not finish')
    return ctx.result'''))
            publish_default()
            assert launch(nightly)[1]["applied"]
            if group_case in {"between", "retry"}:
                wait_for(started.exists, server, seconds=90)
            if group_case in {"cold", "warm", "asset"}:
                group = project / "orchestration/job_groups/nightly_job_group.toml"
                group.write_text(group.read_text().replace('"orders_only_job", ', ''))
            if group_case == "selection":
                spec.write_text(first)
            producer.write_text(original.replace("order_source.order_count", "99"))
            if rebuild:
                warmed = root / "warmed"
                rebuilding = root / "rebuilding"
                producer.write_text(original.split("    return ctx.result")[0] + f'''    from pathlib import Path
    warmed = Path({str(warmed)!r})
    if not warmed.exists():
        warmed.touch()
        return ctx.result(payload={{"rows": 99}})
    if Path({str(rebuilding)!r}).exists():
        return ctx.result(payload={{"rows": 77}})
    import time
    Path({str(rebuilding)!r}).touch()
    for _ in range(600):
        if Path({str(gate)!r}).exists(): break
        time.sleep(0.1)
    else: raise TimeoutError('publication did not finish')
    {"raise ValueError('rebuild failed')" if fail_rebuild else "return ctx.result(payload={'rows': 55})"}
''')
                consumer.write_text(consumer.read_text().replace("return count == 17", "return count == 55"))
                if concurrent:
                    paused = root / "paused"
                    resume = root / "resume"
                    history = root / "history"
                    consumer.write_text(f'''import time
from pathlib import Path
if Path({str(gate)!r}).exists() and not Path({str(paused)!r}).exists():
    Path({str(paused)!r}).touch()
    for _ in range(600):
        if Path({str(resume)!r}).exists(): break
        time.sleep(0.1)
    else: raise TimeoutError('independent writer did not finish')
''' + consumer.read_text().replace("    return count == 55", f'''    current = ctx.result_of(orders)
    first = ctx.results_of(orders, limit=1)
    prior = ctx.results_of(orders, limit=3)
    Path({str(history)!r}).write_text(str([item.payload["rows"] for item in prior]))
    assert len(first) == 1 and first[0] is prior[0] is current
    return count == 55'''))
            if group_case == "resources" or retry_resources:
                # Check a later member before moving its producer, and a rebuilt producer before moving a retry.
                sized_node = producer if retry_resources else consumer
                sized_node.write_text(sized_node.read_text().replace("import asset", "import Resources, asset").replace(
                    "@asset(", "@asset(resources=Resources(gpu=1),"
                ))
            if group_case == "intact":
                consumer.write_text(consumer.read_text().replace("return count == 17", "return count == 99"))
            publish_default()
            if group_case in {"warm", "asset", "retry"} and not retry_resources:
                assert launch({**manual, "job_key": "orders_only_job", "exclude": [], "priority": 10})[1]["applied"]
            if group_case == "retry":
                if rebuild:
                    wait_for(lambda: query("SELECT 1 FROM dgn_runs WHERE run_id=? AND status='success'", manual["run_id"]).fetchone(), server)
                    assert warmed.exists()
                retry = {"run_id": str(uuid4()), "job_group_run_id": nightly["run_id"], "job_key": "counted_job", "scope": "unfinished_nodes", "reason": "readiness"}
                route = "/api/control/runs/retry-member"
                if retry_resources:
                    assert launch(retry, route + "/plan") == (200, None)
                if rebuild:
                    status, plan = launch(retry, route + "/plan")
                    assert status == 200 and plan["generation"] == 2 and plan["rebuild"] == ["asset:orders"], (status, plan)
                    retry = {"request": retry, "plan": plan}
                    route += "/confirm"
                    if changed_plan:
                        producer.write_text(original.replace("order_source.order_count", "88"))
                        publish_default()
                reply = launch(retry, route)
                assert reply == (200, {"applied": True}), reply
                if rebuild:
                    assert launch(retry, route) == (200, {"applied": False})
                    moves = db.execute("SELECT after_json FROM dgn_security_audit WHERE action='run.member_retry_moved'").fetchall()
                    assert len(moves) == (0 if changed_plan else 1), moves
                    if not changed_plan:
                        moved = json.loads(moves[0][0]) if isinstance(moves[0][0], str) else moves[0][0]
                        assert moved["plan"] == plan and moved["attempts"]["counted_job"] == retry["request"]["run_id"], moved
                        assert set(moved["attempts"]) == set(plan["selections"]), moved
                        wait_for(rebuilding.exists, server, seconds=90)
                        if not concurrent:
                            producer.write_text(original.replace("order_source.order_count", "88"))
                            publish_default()
                        assert not seen.exists()
                        gate.touch()
                        if concurrent:
                            wait_for(paused.exists, server, seconds=60)
                            if missing:
                                manifests = [p for p in root.rglob("_manifest.json") if "/orders/v=" in p.as_posix()]
                                assert len(manifests) == 3
                                max(manifests, key=lambda p: p.stat().st_mtime_ns).rename(root / "missing")
                            else:
                                other = str(uuid4())
                                assert launch({**manual, "run_id": other, "job_key": "orders_only_job", "exclude": []})[1]["applied"]
                                wait_for(lambda: query("SELECT 1 FROM dgn_runs WHERE run_id=? AND status='success'", other).fetchone(), server, seconds=60)
                            resume.touch()
            elif group_case == "between":
                gate.touch()
            else:
                stop(location_process)
                stop(server)
                config.write_text(launched)
                server, _ = start("server", "--config", str(config))
                wait_for(lambda: serving(origin), server)
            wait_for(lambda: query("SELECT 1 FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", nightly["run_id"]).fetchone(), server, seconds=150)
            if group_case in {"warm", "asset", "retry"} and not retry_resources:
                assert query(
                    "SELECT status, generation FROM dgn_runs JOIN dgn_publications USING(snapshot_id) WHERE run_id=?",
                    manual["run_id"],
                ).fetchone() == ("success", 2)
            rows = query(
                "SELECT job_key, status, p.generation FROM dgn_runs JOIN dgn_publications p USING(snapshot_id) WHERE parent_run_id=? ORDER BY job_key",
                nightly["run_id"],
            ).fetchall()
            if changed_plan:
                assert seen.read_text().strip() == "17" and not rebuilding.exists(), rows
                assert all(version == 1 for _, _, version in rows), rows
                print("PASS changed plan kept the original checkout")
                return
            if fail_rebuild:
                assert not seen.exists(), (rows, seen.read_text())
                assert ("orders_only_job", "failed", 2) in rows, rows
                print("PASS failed input blocked its consumer")
                return
            if missing:
                assert not seen.exists() and ("counted_job", "failed", 2) in rows, rows
                # The run page quotes this exact worker line until node reports carry the refusal.
                output = read(f"/runs/{retry['request']['run_id']}/follow?output=true")["output"]["page"]
                assert any(row.get("line", {}).get("text") == "counted fail The group retry cannot read its rebuilt result for 'orders'. Start a new group run to rebuild the missing input." for row in output["rows"]), output
                print("PASS missing rebuilt input refused with remedy")
                return
            if rebuild:
                assert seen.read_text().strip() == "55", rows
                if concurrent:
                    assert history.read_text() == "[55, 99]", history.read_text()
                assert ("orders_only_job", "success", 2) in rows and ("counted_job", "success", 2) in rows, rows
                if concurrent:
                    # A standalone check still sees the newest committed result, not the group's.
                    seen.unlink()
                    standalone = str(uuid4())
                    assert launch({**manual, "run_id": standalone, "job_key": "counted_job", "exclude": []})[1]["applied"]
                    wait_for(lambda: query("SELECT 1 FROM dgn_runs WHERE run_id=? AND ended_at IS NOT NULL", standalone).fetchone(), server)
                    assert seen.read_text().strip() == "77"
                    assert history.read_text() == "[77, 55, 99]", history.read_text()
                print("PASS grouped checkout rebuild")
                return
            if group_case == "retry":
                count = seen.read_text().strip()
                assert count == "17", (count, rows)
                family = read(f"/runs/{nightly['run_id']}/family")
                runs = {run["run_id"]: run for run in family["runs"]}
                retried = runs[retry["run_id"]]
                assert retried["rerun_of_run_id"] and (retried["status"], retried["name_generation"]) == ("success", 1), retried
                skips = runs[nightly["run_id"]]["skipped_versions"]
                assert any((s["job_key"], s["generation"], s["reason_code"]) == ("counted_job", 2, "group_retry") for s in skips), skips
                with urlopen(Request(base + "/changes", headers=headers), timeout=10) as feed:
                    assert feed.readline().strip() == b"event: changed"
                    producer.write_text(original.replace("order_source.order_count", "55"))
                    publish_default()
                    wait_for(lambda: f"snapshot:{location}" in feed.readline().decode(), server)
                serving_now = next(p for p in read("/publication-history?limit=5") if p["serving"])
                assert serving_now["generation"] == 3, serving_now
                history = read(f"/runs/{nightly['run_id']}/family")["runs"]
                assert next(r for r in history if r["run_id"] == nightly["run_id"])["skipped_versions"] == skips
                print("PASS grouped checkout", group_case)
                return
            generation = 2 if group_case == "intact" else 1
            status = "failed" if group_case == "warm" else "success"
            assert rows == [("counted_job", status, generation), ("orders_only_job", "success", generation)], (group_case, rows)
            assert seen.read_text().strip() == ("99" if group_case == "intact" else "17")
            if group_case == "intact":
                for page in (read("/runs?limit=5"), read(f"/runs/{nightly['run_id']}/family")):
                    parent = next(r for r in page["runs"] if r["run_id"] == nightly["run_id"])
                    assert parent["name_generation"] == 1 and not parent.get("queued_generation"), parent
                    children = [r["name_generation"] for r in page["runs"] if r.get("parent_run_id") == nightly["run_id"]]
                    assert children == [2, 2], page
            print("PASS grouped checkout", group_case)
            return
        # Only source paths count against the approval limit, not generated worker files.
        subprocess.run(["git", "init", "-q"], cwd=project, check=True)
        sources = project / "inventory"
        sources.mkdir()
        for index in range(200):
            (sources / f"orders_{index:04}_{'a' * 80}.txt").touch()
        refused = run("publish", "--snapshot", "default", "--no-browser", *scope)
        assert refused.returncode and "publication approval request is too large" in refused.stderr, refused
        assert not db.execute("SELECT 1 FROM dgn_publications").fetchone()
        # Moving staged additions out of the published tree leaves no source deletions.
        subprocess.run(["git", "add", "inventory"], cwd=project, check=True)
        (project / ".dagnet").mkdir(exist_ok=True)
        sources.rename(project / ".dagnet" / "generated")
        publish_default()
        (checked_in,) = wait_for(
            lambda: db.execute(
                "SELECT health_json FROM dgn_location_instances WHERE location_id=? AND target='local'",
                (location,),
            ).fetchone(),
            location_process,
        )
        stop(location_process)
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
        with urlopen(
            Request(origin + "/api/control/bootstrap", headers=headers), timeout=5
        ) as response:
            access = json.loads(response.read())["access"]
        assert access["principal_id"] == person and access["name"] == "orders"
        assert [(row["location_id"], row["target"]) for row in access["locations"]] == [
            (location, "local")
        ]
        assert "view" in access["locations"][0]["actions"]
        with urlopen(
            Request(origin + "/api/admin/server", headers=headers), timeout=5
        ) as response:
            retention = json.loads(response.read())["retention"]
        assert retention["run_log_days"] == 14 and retention["audit_days"] is None
        assert (retention["run_summary_days"], retention["scheduler_event_days"]) == (90, 30)
        short = root / "short-summaries.toml"
        short.write_text(
            config.read_text()
            .replace(f"port = {port}", "port = 0")
            .replace("scheduler_event_days = 30", "run_summary_days = 3")
        )
        refused = run("server", "--config", str(short))
        assert refused.returncode != 0, refused
        assert "run_summary_days (3) must be at least run_log_days (14)" in refused.stderr, refused
        (trigger,) = db.execute(
            "SELECT trigger_id FROM dgn_triggers WHERE location_id=? AND target='local'",
            (location,),
        ).fetchone()
        change = {
            "event_id": "0190a000-0000-7000-8000-000000000001",
            "trigger_id": trigger,
            "actor": "orders",
            "reason": "readiness",
            "change": {"kind": "pause"},
        }
        try:
            with urlopen(
                Request(
                    origin + "/api/control/triggers",
                    data=json.dumps(change).encode(),
                    headers=headers,
                ),
                timeout=5,
            ):
                raise AssertionError("dgn server must refuse trigger changes")
        except HTTPError as error:
            assert error.code == 400
            assert "cannot change triggers yet" in error.read().decode()
        feed = urlopen(
            Request(
                f"{origin}/api/control/locations/{location}/targets/local/changes",
                headers=headers,
            ),
            timeout=5,
        )
        with closing(feed):
            lines = [feed.readline().decode().strip() for _ in range(3)]
        assert lines == ["event: changed", 'data: {"topic":"all"}', "id: 1:1"], lines
        with urlopen(origin + "/api/openapi.json", timeout=5) as response:
            contract = json.load(response)
        assert "/api/control/bootstrap" in contract["paths"]
        assert "PersonAccess" in contract["components"]["schemas"]
        print("PASS signed-in shell")
        (run_id,) = wait_for(
            lambda: db.execute(
                "SELECT run_id FROM dgn_runs WHERE snapshot_id=? AND job_key='orders_job' AND origin='schedule' AND status='success' AND started_at IS NOT NULL AND ended_at IS NOT NULL AND worker_instance IS NULL",
                (snapshot,),
            ).fetchone(),
            server,
            seconds=150,
        )
        UUID(run_id)
        print("PASS claim and run")
        assert any(
            row["run_id"] == run_id
            for row in json.loads(invoke("runs", *scope, "--json"))
        )
        run_record = json.loads(invoke("runs", "show", run_id, *scope, "--json"))["run"]
        assert run_record["run_id"] == run_id and run_record["status"] == "success"
        print("PASS run record")
        listed = read("/runs?limit=5")
        (row,) = [row for row in listed["runs"] if row["run_id"] == run_id]
        assert row["kind"] == "job" and row["origin"] == "schedule"
        assert row["job_key"] == "orders_job" and row["status"] == "success"
        assert {"asset:orders", "check:counted"} <= set(row["selection"]), row
        assert listed["unreadable"] == []
        assert read("/runs?node=asset:orders&limit=5")["runs"][0]["run_id"] == run_id
        family = read(f"/runs/{run_id}/family")
        assert family["full"] and run_id in family["run_ids"], family
        nodes = {node["node_key"]: node["status"] for node in read(f"/runs/{run_id}/nodes")}
        assert nodes["asset:orders"] == "success", nodes
        assert nodes["check:counted"] == "success", nodes
        changes = read(f"/runs/{run_id}/node-changes")
        assert changes["full"] and changes["runs"][0]["run_id"] == run_id, changes
        assert {"asset:orders", "check:counted"} <= {
            node["node_key"] for node in changes["runs"][0]["nodes"]
        }, changes
        assert {"from": "asset:orders", "to": "check:counted"} in read(f"/runs/{run_id}/edges")
        assert read(f"/runs/{run_id}/root-failures") == []
        assert read(f"/runs/{run_id}/lost-run-blocks") == {"blocked_by": [], "blocking": None}
        listed_nodes = {node["key"]: node for node in read("/nodes")}
        assert listed_nodes["check:counted"]["check"], listed_nodes
        assert listed_nodes["check:counted"]["depends_on"] == ["asset:orders"], listed_nodes
        declared = listed_nodes["asset:orders"]
        assert declared["path"] == "python/nodes/orders.py", declared
        assert declared["description"] == "Read the count from the injected source.", declared
        assert declared["columns"] == [{"name": "rows", "type": "integer", "nullable": None, "description": "Orders counted"}], declared
        assert declared["column_lineage"] == {"rows": [{"node": "order_feed", "column": "order_count"}]}, declared
        assert listed_nodes["check:counted"]["columns"] == [], listed_nodes
        assert (listed_nodes["check:counted"]["severity"], declared["severity"]) == ("error", None), listed_nodes
        node_states = read("/node-states")
        assert node_states["version"] >= 1, node_states
        assert {
            key: (state["status"], state["run_id"]) for key, state in node_states["states"].items()
        } == {"asset:orders": ("success", run_id), "check:counted": ("success", run_id)}, node_states
        # Each state names the definition its run built, which the served snapshot still holds.
        assert {key: state["definition_hash"] for key, state in node_states["states"].items()} == {
            key: listed_nodes[key]["definition_hash"] for key in ("asset:orders", "check:counted")
        }, (node_states, listed_nodes)
        assert all(len(node["definition_hash"]) == 64 for node in listed_nodes.values()), listed_nodes
        for path in ("nodes", "node-states"):
            assert "/api/control/locations/{location_id}/targets/{target}/" + path in contract["paths"]
        with urlopen(Request(base + "/checks", headers=headers), timeout=5) as reply:
            checks_tag = reply.headers["ETag"]
            latest_checks = json.loads(reply.read())
        assert [(check["node_key"], check["status"], check["recent_outcomes"]) for check in latest_checks] == [
            ("check:counted", "success", ["success"])
        ], latest_checks
        try:
            with urlopen(
                Request(base + "/checks", headers={**headers, "If-None-Match": checks_tag}),
                timeout=5,
            ):
                raise AssertionError("an unchanged check list must answer 304")
        except HTTPError as error:
            assert error.code == 304
        history = read("/checks/check:counted?limit=5")
        assert history and history[0]["run_id"] == latest_checks[0]["run_id"], history
        assert read("/checks/check:nothing") == []
        assert read(f"/checks/check:counted/results/{UUID(int=2)}/evidence") is None
        try:
            with urlopen(
                Request(base + f"/runs/{run_id}/checks/check:counted/evidence", headers=headers),
                timeout=5,
            ):
                raise AssertionError("asset checks keep no evidence")
        except HTTPError as error:
            assert error.code == 404
        everything = read("/selection")
        assert (everything["count"], everything["keys"], everything["error"]) == (
            2,
            ["asset:orders", "check:counted"],
            None,
        ), everything
        snapshot_id = everything["snapshot_id"]
        assert read("/selection?select=orders&exclude=counted")["keys"] == ["asset:orders"]
        assert read("/selection?select=job:orders_job,kind:check")["keys"] == ["check:counted"]
        assert read("/selection?select=job_group:nightly_job_group")["keys"] == ["asset:orders", "check:counted"]
        assert read("/selection?select=job:nightly_job_group")["error"]["message"] == "Unknown asset selector: job:nightly_job_group"
        assert read("/selection?select=tag:daily&limit=1") == {
            "snapshot_id": snapshot_id,
            "count": 2,
            "audits": 0,
            "keys": ["asset:orders"],
            "next_offset": 1,
            "error": None,
        }
        refused = read("/selection?select=nothing")
        assert (refused["count"], refused["error"]["code"], refused["error"]["message"]) == (
            0,
            None,
            "Unknown asset selector: nothing",
        ), refused
        assert read("/selection/vocabulary") == {
            "snapshot_id": snapshot_id,
            "tags": [{"value": "daily", "count": 2}],
            "kinds": [{"value": "asset", "count": 1}, {"value": "check", "count": 1}],
            "names": [{"value": "counted", "count": 1}, {"value": "orders", "count": 1}],
        }
        assert read("/selection/variables") == {
            "snapshot_id": snapshot_id,
            "any_readers": 0,
            "variables": [],
        }
        assert read("/selection/runs") == {"runs": {}, "error": None}
        assert read(f"/selection/runs?ids={run_id[:8]}") == {
            "runs": {},
            "error": "asset selectors name no past runs",
        }
        for path in ("selection", "selection/vocabulary", "selection/variables", "selection/runs"):
            assert "/api/control/locations/{location_id}/targets/{target}/" + path in contract["paths"]
        assert read("/lost-run-blocks") == []
        assert "/api/control/locations/{location_id}/targets/{target}/lost-run-blocks" in contract["paths"]
        try:
            with urlopen(
                Request(
                    origin + f"/api/control/runs/{run_id}/confirm-stopped",
                    data=json.dumps({"reason": "checked the warehouse"}).encode(),
                    headers=headers,
                ),
                timeout=5,
            ):
                raise AssertionError("dgn server must refuse confirming an asset run stopped")
        except HTTPError as error:
            assert error.code == 400
            assert "wasn't lost" in error.read().decode()
        assert read("/nodes/asset:orders/runs")[0]["run_id"] == run_id
        assert read("/nodes/check:counted/runs")[0]["run_id"] == run_id
        assert read("/runs?node=check:counted&limit=5")["runs"][0]["run_id"] == run_id
        try:
            with urlopen(Request(base + f"/runs/{UUID(int=1)}/nodes", headers=headers), timeout=5):
                raise AssertionError("an unknown run must not be found")
        except HTTPError as error:
            assert error.code == 404
            # A refused read of a run names its request and the run in its reply and in one server log line.
            missing = json.loads(error.read().decode())
            assert missing["request_id"] == error.headers["x-request-id"], missing
            assert missing["run_id"] == str(UUID(int=1)), missing
        wait_for(
            lambda: f"with HTTP 404 (request {missing['request_id']}, run {UUID(int=1)})" in server.log.read_text(),
            server,
        )
        try:
            with urlopen(
                Request(
                    origin + "/api/control/runs/adhoc",
                    data=json.dumps({"run_id": run_id}).encode(),
                    headers=headers,
                ),
                timeout=5,
            ):
                raise AssertionError("dgn server must refuse ad-hoc runs")
        except HTTPError as error:
            assert error.code == 400
            assert "runs only published jobs" in error.read().decode()
        assert "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/edges" in contract["paths"]
        events = read(f"/runs/{run_id}/events")
        assert any(
            event["event_type"] == "run_finished" and event["outcome"] == "success"
            for event in events
        ), events
        assert any(event.get("node_key") == "asset:orders" for event in events), events
        assert read(f"/runs/{run_id}/events?types=run_started")[0]["event_type"] == "run_started"
        assert read(f"/runs/{run_id}/output") == {"errors": []}
        followed = read(f"/runs/{run_id}/follow?output=true")
        assert followed["events"] == events
        cursors = [event["storage_id"] for event in events]
        assert cursors == sorted(set(cursors))
        first = read(f"/runs/{run_id}/follow?events_limit=2")["events"]
        assert first == events[:2] and len(events) > 2
        rest = read(f"/runs/{run_id}/follow?events_after={first[-1]['storage_id']}")
        assert rest["events"] == events[2:]
        assert read(f"/runs/{run_id}/follow?events_after={cursors[-1]}")["events"] == []
        assert followed["output"]["state"] == "read", followed["output"]
        assert "verified 17 orders" in json.dumps(followed["output"]["page"])
        # An output read that fails comes back as its own part: the events still come, and the server logs it.
        chunks = sorted(path for path in root.rglob("*.zst") if run_id in path.parts)
        assert chunks, "the run's output is stored"
        for chunk in chunks:
            chunk.rename(chunk.with_suffix(".aside"))
        try:
            partial = read(f"/runs/{run_id}/follow?output=true&output_from=1")
        finally:
            for chunk in chunks:
                chunk.with_suffix(".aside").rename(chunk)
        assert partial["events"] == events
        assert partial["output"]["state"] == "failed", partial["output"]
        assert partial["output"]["reason"], partial["output"]
        wait_for(lambda: f"Follow of run {run_id} (request " in server.log.read_text(), server)
        assert "came without its output" in server.log.read_text()
        assert read(f"/runs/{run_id}/nodes/asset:orders/error")["node_key"] == "asset:orders"
        assert read(f"/runs/{run_id}/nodes/check:counted/error")["node_key"] == "check:counted"
        asked = {
            "nodes": [
                {"run_id": run_id, "node_key": "asset:orders"},
                {"run_id": str(UUID(int=1)), "node_key": "asset:orders"},
            ]
        }
        with urlopen(
            Request(base + "/node-errors", data=json.dumps(asked).encode(), headers=headers),
            timeout=5,
        ) as reply:
            first, unknown = json.loads(reply.read())
        assert first["error"]["node_key"] == "asset:orders" and first["refusal"] is None
        assert unknown["error"] is None and unknown["refusal"] is None
        print("PASS run reads")
        jobs = {job["job_key"]: job for job in read("/jobs")}
        assert jobs["orders_job"]["kind"] == "job", jobs
        assert {"asset:orders", "check:counted"} <= set(jobs["orders_job"]["selection"]), jobs
        detail = read("/jobs/orders_job")
        assert detail["selection"] == jobs["orders_job"]["selection"], detail
        assert detail["members"] == [] and detail["member_of"] == [], detail
        assert detail["variables"] == [] and detail["select"] == "tag:daily", detail
        job_file = "orchestration/jobs/orders_job.toml"
        assert detail["declared_at"] == {"path": job_file, "line": 1}, detail
        assert detail["declaration"] == {
            "source_file": job_file,
            "line": 1,
            "code": (project / job_file).read_text(),
        }, detail
        assert jobs["nightly_job_group"]["kind"] == "job_group", jobs
        assert set(jobs["nightly_job_group"]["selection"]) == {"asset:orders", "check:counted"}, jobs
        grouped = read("/jobs/nightly_job_group")
        assert {member["job_key"] for member in grouped["members"]} == {"orders_only_job", "counted_job"}, grouped
        try:
            with urlopen(Request(base + "/jobs/no_such_job", headers=headers), timeout=5):
                raise AssertionError("an unknown job must not be found")
        except HTTPError as error:
            assert error.code == 404
        providers = read("/providers")
        assert providers["snapshot_id"] == snapshot, providers
        feeding = [key for key, job in jobs.items() if "asset:orders" in job["selection"]]
        assert providers["providers"] == [
            {
                "name": "order_source",
                "class": "python.providers.order_source.provider.OrderSource",
                "description": "Order count supplied by this installation.",
                "path": "python/providers/order_source/provider.py",
                "settings": [
                    {
                        "name": "order_count",
                        "type": "int",
                        "required": True,
                        "secret": False,
                        "env": "ORDER_COUNT",
                        "description": None,
                        "missing": False,
                    }
                ],
                "used_by": [{"kind": "asset", "name": "orders"}],
                "nodes": ["asset:orders"],
                "jobs": feeding,
                "job_nodes": {key: ["asset:orders"] for key in feeding},
            }
        ], providers
        code = read("/nodes/asset:orders/code")
        orders_source = (Path(__file__).parent / "orders/python/nodes/orders.py").read_text().splitlines()
        assert code == {
            "path": "python/nodes/orders.py",
            "line": 4,
            "end_line": 11,
            "source": "\n".join(orders_source[3:11]),
        }, code
        try:
            with urlopen(Request(base + "/nodes/asset:no_such_node/code", headers=headers), timeout=5):
                raise AssertionError("an unknown node has no source")
        except HTTPError as error:
            assert error.code == 404
        (published, *_) = read("/snapshots?limit=5")
        assert published["snapshot_id"] == snapshot and published["version"], published
        assert published["connection"] is None, published
        with urlopen(
            Request(f"{origin}/api/admin/locations/{location}/targets/local/roles", headers=headers),
            timeout=5,
        ) as reply:
            roles = {role["key"]: role for role in json.loads(reply.read())}
        assert roles["admin"]["builtin"] and roles["admin"]["holders"] >= 1, roles
        for path in ("jobs", "jobs/{job_key}", "providers", "snapshots", "nodes/{node_key}/code"):
            assert "/api/control/locations/{location_id}/targets/{target}/" + path in contract["paths"]
        assert "/api/admin/locations/{location_id}/targets/{target}/roles" in contract["paths"]
        discovered = read("/discovered")
        assert discovered["snapshot_id"] == snapshot and discovered["sets"] == [], discovered
        try:
            with urlopen(
                Request(
                    base + "/republish",
                    data=json.dumps({"request_id": str(uuid4()), "reason": "readiness"}).encode(),
                    headers=headers,
                ),
                timeout=5,
            ):
                raise AssertionError("dgn server must refuse republishing")
        except HTTPError as error:
            assert error.code == 400
            assert "no location worker to publish again" in error.read().decode()
        for path in ("discovered", "republish", "republish/{request_id}"):
            assert "/api/control/locations/{location_id}/targets/{target}/" + path in contract["paths"]
        print("PASS published reads")
        listed = {trigger["name"]: trigger for trigger in read("/triggers")}
        schedule = listed["orders_job"]
        assert schedule["job_key"] == "orders_job" and len(schedule["upcoming"]) == 5, schedule
        assert schedule["latest_tick"]["trigger_id"] == schedule["trigger_id"], schedule
        assert schedule["declaration"]["source_file"] == job_file, schedule
        watch = listed["watch_orders"]
        assert watch["declaration"]["source_file"] == "orchestration/watch.py", watch
        assert watch["declaration"]["line"] == 4, watch
        assert watch["declaration"]["code"].startswith("@sensor("), watch
        assert watch["job_key"] is None and watch["upcoming"] == [], watch
        assert watch["status"] == "paused", watch
        sensor = read(f"/triggers/{watch['trigger_id']}/sensor?limit=5")
        assert sensor["evaluations"] == [] and sensor["run_requests"] == [], sensor
        assert sensor["cursor"] is None and sensor["failing"] is None, sensor
        assert sensor["paused"] == {
            "backlog": {"events": 0, "more": False},
            "paused_at": None,
            "on_resume": None,
            "can_skip": True,
        }, sensor
        assert len(sensor["definition_fingerprint"]) == 64, sensor
        assert "latest_sensor_tick" not in watch and "sensor_failing" not in watch, watch
        try:
            with urlopen(Request(base + f"/triggers/{UUID(int=1)}/sensor", headers=headers), timeout=5):
                raise AssertionError("an unknown sensor must not be found")
        except HTTPError as error:
            assert error.code == 404
        trial = read("/sensors/watch_orders/events?latest=true")
        assert trial["sensor"] == "watch_orders" and trial["function"] == "watch_orders", trial
        assert trial["when"] is None and trial["events"] == [], trial
        for missing in ("/sensors/no_such_sensor/events", "/sensors/watch_orders/events?run=" + str(UUID(int=1))):
            try:
                with urlopen(Request(base + missing, headers=headers), timeout=5):
                    raise AssertionError("a trial with nothing to choose must conflict")
            except HTTPError as error:
                assert error.code == 409, (missing, error.code)
        for path in ("triggers", "triggers/{trigger_id}/sensor", "sensors/{name}/events"):
            assert "/api/control/locations/{location_id}/targets/{target}/" + path in contract["paths"]
        print("PASS triggers and sensor state")

        def problems():
            with urlopen(Request(origin + "/api/control/platform/problems", headers=headers), timeout=5) as reply:
                return json.loads(reply.read())

        quiet = wait_for(lambda: (listed := problems())["broken_locations"] and listed, server, seconds=120)
        assert set(quiet) == {
            "scheduler_leader",
            "scheduler_lease_expires_at",
            "scheduler_lease_holder",
            "scheduler_lease_epoch",
            "servers",
            "broken_locations",
            "failing_locations",
            "failing_forwarding",
            "overdue_ticks",
            "low_calendars",
            "calendar_renewals",
            "skipped_triggers",
            "dropped_calendar_times",
            "rechecked_sensors",
            "skipped_events",
        }, quiet
        assert quiet["scheduler_leader"] is True and quiet["scheduler_lease_epoch"] >= 1, quiet
        UUID(quiet["scheduler_lease_holder"])
        (broken,) = quiet["broken_locations"]
        assert (broken["location_id"], broken["location_name"], broken["target"], broken["tier"]) == (
            location,
            "orders",
            "local",
            "needs_attention",
        ), broken
        for key in (
            "failing_locations",
            "failing_forwarding",
            "low_calendars",
            "calendar_renewals",
            "skipped_triggers",
            "dropped_calendar_times",
            "rechecked_sensors",
            "skipped_events",
        ):
            assert quiet[key] == [], (key, quiet[key])
        target_health = read("/health")
        assert set(target_health) == {"state", "verdict", "observations", "release_refusal", "failed_deploy"}
        assert target_health["state"] == "not_checking_in", target_health
        assert target_health["verdict"] == {"fact": "not_checking_in", "tier": "needs_attention"}, target_health
        (seen,) = target_health["observations"]
        heartbeat = json.loads(checked_in) if isinstance(checked_in, str) else checked_in
        assert seen["report"] == {**heartbeat, "health": {"kind": "heartbeat"}}, seen
        assert target_health["release_refusal"] is None and target_health["failed_deploy"] is None
        for path in ("/api/control/platform/problems", "/api/control/locations/{location_id}/targets/{target}/health"):
            assert path in contract["paths"], path
        print("PASS problems and health")
        assert "verified 17 orders" in invoke("logs", run_id, *scope)
        check = ["logs", run_id, *scope, "--node", "check:counted", "--stream"]
        assert "verified 17 orders" in invoke(*check, "stdout")
        assert "verified 17 orders" not in invoke(*check, "stderr")
        print("PASS compute log")

        watched = urlopen(
            Request(f"{origin}/api/control/locations/{location}/targets/local/changes", headers=headers),
            timeout=5,
        )
        watched_states = read("/node-states")
        assert launch(manual) == (200, {"applied": True, "run_id": manual["run_id"]})
        assert launch(manual) == (200, {"applied": False, "run_id": manual["run_id"]})
        assert launch({**manual, "reason": "another"})[0] == 400
        unknown = launch({**manual, "run_id": str(uuid4()), "job_key": "missing_job"})
        assert unknown[0] == 400 and "no job missing_job" in json.dumps(unknown[1]), unknown
        emptied = launch({**manual, "run_id": str(uuid4()), "exclude": ["asset:orders", "check:counted"]})
        assert emptied[0] == 400 and "Empty asset selection" in json.dumps(emptied[1]), emptied
        planned = launch(
            {**manual, "run_id": str(uuid4()), "select": ["job:orders_job,kind:asset"], "exclude": []},
            "/api/control/runs/plan",
        )
        assert planned[0] == 200 and planned[1]["selection"] == ["asset:orders", "check:counted"], planned
        wait_for(
            lambda: db.execute(
                "SELECT 1 FROM dgn_runs WHERE run_id=? AND origin='manual' AND status='success' AND requested_by LIKE 'principal:%' AND trigger_id IS NULL",
                (manual["run_id"],),
            ).fetchone(),
            server,
            seconds=150,
        )
        nodes = read(f"/runs/{manual['run_id']}/nodes")
        assert [node["node_key"] for node in nodes] == ["asset:orders"], nodes
        wait_for(
            lambda: read("/node-states")["states"]["asset:orders"]["run_id"]
            != watched_states["states"]["asset:orders"]["run_id"],
            server,
            seconds=30,
        )
        assert read("/node-states")["version"] > watched_states["version"]
        watched.close()
        alone = {**manual, "run_id": str(uuid4()), "exclude": ["asset:orders"]}
        assert launch(alone) == (200, {"applied": True, "run_id": alone["run_id"]})
        wait_for(
            lambda: db.execute(
                "SELECT 1 FROM dgn_runs WHERE run_id=? AND status='success'",
                (alone["run_id"],),
            ).fetchone(),
            server,
            seconds=150,
        )
        nodes = read(f"/runs/{alone['run_id']}/nodes")
        assert [node["node_key"] for node in nodes] == ["check:counted"], nodes
        # The list's recent outcomes are the check's own history, oldest first.
        recent = read("/checks")[0]["recent_outcomes"]
        assert len(recent) >= 2 and recent == [r["status"] for r in reversed(read("/checks/check:counted?limit=20"))], recent
        print("PASS manual launch")

        def change(path, body):
            try:
                with urlopen(
                    Request(origin + "/api/control/runs/" + path, data=json.dumps(body).encode(), headers=headers),
                    timeout=5,
                ) as reply:
                    return 200, json.loads(reply.read())
            except HTTPError as error:
                return error.code, error.read().decode()

        def ended(run, status):
            return wait_for(
                lambda: db.execute(
                    "SELECT origin, rerun_of_run_id FROM dgn_runs WHERE run_id=? AND status=?",
                    (run, status),
                ).fetchone(),
                server,
                seconds=150,
            )

        rerun = {
            "run_id": str(uuid4()),
            "source_run_id": manual["run_id"],
            "from_failure": False,
            "reason": "readiness",
            "priority": 0,
            "nodes": ["asset:orders"],
        }
        outside = change("rerun", {**rerun, "nodes": ["check:counted"]})
        assert outside[0] == 400 and "in the source run's selection" in outside[1], outside
        succeeded = change("rerun", {**rerun, "nodes": [], "from_failure": True})
        assert succeeded[0] == 400 and "no failed, cancelled" in succeeded[1], succeeded
        assert change("rerun", rerun) == (200, {"applied": True})
        assert change("rerun", rerun) == (200, {"applied": False})
        assert ended(rerun["run_id"], "success") == ("rerun", manual["run_id"])
        assert [node["node_key"] for node in read(f"/runs/{rerun['run_id']}/nodes")] == ["asset:orders"]
        assert rerun["run_id"] in read(f"/runs/{manual['run_id']}/family")["run_ids"]
        stopped = {**manual, "run_id": str(uuid4()), "exclude": []}
        assert launch(stopped)[1]["applied"]
        cancel = {"run_id": stopped["run_id"], "event_id": str(uuid4()), "reason": "readiness"}
        cancelled = change("cancel", cancel)
        assert cancelled == (200, {"applied": True}), cancelled
        assert change("cancel", cancel) == (200, {"applied": False})
        ended(stopped["run_id"], "cancelled")
        again = {**rerun, "run_id": str(uuid4()), "source_run_id": stopped["run_id"], "nodes": [], "from_failure": True}
        assert change("rerun", again) == (200, {"applied": True})
        assert ended(again["run_id"], "success") == ("rerun", stopped["run_id"])
        print("PASS run changes")

        def members(group_run):
            return db.execute(
                "SELECT job_key, status, started_at, ended_at, run_id FROM dgn_runs WHERE parent_run_id=? ORDER BY queued_at, job_key",
                (group_run,),
            ).fetchall()

        assert launch(nightly) == (200, {"applied": True, "run_id": nightly["run_id"]})
        ended(nightly["run_id"], "success")
        ran = {row[0]: row for row in members(nightly["run_id"])}
        assert {key: row[1] for key, row in ran.items()} == {
            "orders_only_job": "success",
            "counted_job": "success",
        }, ran
        assert ran["counted_job"][2] >= ran["orders_only_job"][3], ran
        print("PASS job group run")
        stopped_group = {**nightly, "run_id": str(uuid4())}
        assert launch(stopped_group)[1]["applied"]
        member_cancel = {
            "event_id": str(uuid4()),
            "job_group_run_id": stopped_group["run_id"],
            "job_key": "counted_job",
            "reason": "readiness",
        }
        cancelled = change("cancel-member", member_cancel)
        assert cancelled == (200, {"applied": True}), cancelled
        assert change("cancel-member", member_cancel) == (200, {"applied": False})
        ended(stopped_group["run_id"], "cancelled")
        ran = {row[0]: row[1] for row in members(stopped_group["run_id"])}
        assert ran == {"orders_only_job": "success", "counted_job": "cancelled"}, ran
        resumed = {**rerun, "run_id": str(uuid4()), "source_run_id": stopped_group["run_id"], "nodes": [], "from_failure": True}
        assert change("rerun", resumed) == (200, {"applied": True})
        ended(resumed["run_id"], "success")
        ran = {row[0]: row[1] for row in members(resumed["run_id"])}
        assert ran == {"counted_job": "success"}, ran
        print("PASS job group changes")
        env[LOCATION_TOKEN_ENV] = json.loads(
            invoke(
                "admin",
                "issue-location-token",
                location,
                "--expires-at",
                (datetime.now(UTC) + timedelta(hours=1)).isoformat(),
                "--json",
            )
        )["bearer"]
        location_process, _ = start("location-worker", "serve", *scope)
        del env[LOCATION_TOKEN_ENV]
        named = {**manual, "run_id": str(uuid4()), "snapshot": "my_branch"}
        unpublished = launch(named)
        assert unpublished[0] == 400 and "as snapshot my_branch" in json.dumps(
            unpublished[1]
        ), unpublished
        invoke("publish", "--snapshot", "my_branch", *scope)
        stop(location_process)
        unnamed = run("build", "--snapshot", "my_branch", *scope)
        assert unnamed.returncode == 2 and "job:<name>" in unnamed.stderr, unnamed
        queued = json.loads(
            invoke(
                "build",
                "job:orders_job",
                "--exclude",
                "check:counted",
                "--snapshot",
                "my_branch",
                "--json",
                *scope,
            )
        )
        assert queued["snapshot"] == "my_branch", queued
        wait_for(
            lambda: db.execute(
                "SELECT 1 FROM dgn_runs r JOIN dgn_publications p ON p.snapshot_id=r.snapshot_id "
                "WHERE r.run_id=? AND r.status='success' AND p.name='my_branch' AND r.origin='manual'",
                (queued["run_id"],),
            ).fetchone(),
            server,
            seconds=150,
        )
        written = {path.name for path in root.rglob("snapshot=*") if path.is_dir()}
        assert written == {"snapshot=default", "snapshot=my_branch"}, written
        environments = [path for path in (project / ".dagnet/envs").iterdir() if path.is_dir()]
        assert environments and all((path / ".used").is_file() for path in environments), environments
        print("PASS named snapshot launch")
        launched = config.read_text()
        config.write_text(launched.split("[[sandbox_workers.local]]")[0] + "[trusted_proxy]" + launched.split("[trusted_proxy]")[1])
        stop(server)
        server, _ = start("server", "--config", str(config))
        wait_for(lambda: serving(origin), server)
        narrowed = {
            "run_id": str(uuid4()), "source_run_id": queued["run_id"], "from_failure": False,
            "reason": "orders only", "priority": 0, "nodes": ["asset:orders"],
        }
        assert change("rerun", narrowed) == (200, {"applied": True})
        waiting = json.loads(
            invoke(
                "build", "job:orders_job", "--exclude", "check:counted",
                "--snapshot", "my_branch", "--json", *scope,
            )
        )
        assert not waiting["joined"] and waiting["run_id"] != narrowed["run_id"], waiting
        joined = json.loads(
            invoke(
                "build", "job:orders_job", "--exclude", "check:counted",
                "--snapshot", "my_branch", "--json", *scope,
            )
        )
        assert joined["joined"] and joined["run_id"] == waiting["run_id"], joined
        separate = json.loads(
            invoke(
                "build", "job:orders_job", "asset:orders",
                "--snapshot", "my_branch", "--json", *scope,
            )
        )
        assert not separate["joined"] and separate["run_id"] != waiting["run_id"], separate
        urgent = launch({**manual, "run_id": str(uuid4()), "snapshot": "my_branch", "priority": 5})
        assert urgent[0] == 200 and urgent[1]["run_id"] != waiting["run_id"], urgent
        (project / "python/nodes/returns.py").write_text(
            "from dagnet.assets import asset\n\n\n"
            '@asset(tags=["daily"])\ndef returns(ctx):\n    """Count returns."""\n    return 3\n'
        )
        env[LOCATION_TOKEN_ENV] = json.loads(
            invoke(
                "admin", "issue-location-token", location, "--expires-at",
                (datetime.now(UTC) + timedelta(hours=1)).isoformat(), "--json",
            )
        )["bearer"]
        location_process, _ = start("location-worker", "serve", *scope)
        del env[LOCATION_TOKEN_ENV]
        invoke("publish", "--snapshot", "my_branch", *scope)
        stop(location_process)
        config.write_text(launched)
        stop(server)
        server, _ = start("server", "--config", str(config))
        wait_for(lambda: serving(origin), server)
        wait_for(
            lambda: db.execute(
                "SELECT 1 FROM dgn_runs r JOIN dgn_publications p ON p.snapshot_id=r.snapshot_id "
                "WHERE r.run_id=? AND r.status='success' AND p.name='my_branch' "
                "AND r.snapshot_id<>(SELECT snapshot_id FROM dgn_runs WHERE run_id=?)",
                (waiting["run_id"], queued["run_id"]),
            ).fetchone(),
            server,
            seconds=150,
        )
        built = {node["node_key"] for node in read(f"/runs/{waiting['run_id']}/nodes")}
        assert built == {"asset:orders", "asset:returns"}, built
        (shown,) = [row for row in read("/runs?limit=20")["runs"] if row["run_id"] == waiting["run_id"]]
        assert shown["snapshot_name"] == "my_branch", shown
        assert shown["queued_generation"] < shown["name_generation"], shown
        wait_for(
            lambda: db.execute(
                "SELECT 1 FROM dgn_runs WHERE run_id=? AND status='success'", (separate["run_id"],)
            ).fetchone(),
            server,
            seconds=150,
        )
        built = {node["node_key"] for node in read(f"/runs/{separate['run_id']}/nodes")}
        assert built == {"asset:orders", "check:counted"}, built
        print("PASS waiting run moves to the newest generation")
        wait_for(
            lambda: db.execute(
                "SELECT 1 FROM dgn_runs WHERE run_id=? AND status='success' "
                "AND snapshot_id=(SELECT snapshot_id FROM dgn_runs WHERE run_id=?)",
                (narrowed["run_id"], queued["run_id"]),
            ).fetchone(),
            server,
            seconds=150,
        )
        built = [node["node_key"] for node in read(f"/runs/{narrowed['run_id']}/nodes")]
        assert built == ["asset:orders"], built
        print("PASS a waiting rerun keeps its source's generation and nodes")
        print("PASS identical waiting runs join")
        config.write_text(launched.split("[[sandbox_workers.local]]")[0] + "[trusted_proxy]" + launched.split("[trusted_proxy]")[1])
        stop(server)
        server, _ = start("server", "--config", str(config))
        wait_for(lambda: serving(origin), server)
        same = ("build", "job:orders_job", "--exclude", "check:counted", "--snapshot", "my_branch", "--json", *scope)
        pinned = json.loads(invoke(*same))
        (project / "python/nodes/returns.py").write_text(
            "from dagnet.assets import asset\n\n\n"
            '@asset(tags=["daily"])\ndef returns(ctx):\n    """Count returns."""\n    return 4\n'
        )
        env[LOCATION_TOKEN_ENV] = json.loads(
            invoke(
                "admin", "issue-location-token", location, "--expires-at",
                (datetime.now(UTC) + timedelta(hours=1)).isoformat(), "--json",
            )
        )["bearer"]
        location_process, _ = start("location-worker", "serve", *scope)
        del env[LOCATION_TOKEN_ENV]
        waiting_group = {**nightly, "run_id": str(uuid4())}
        assert launch(waiting_group)[1]["applied"]
        invoke("publish", "--snapshot", "my_branch", "--pin-queued", *scope)
        (project / "python/nodes/returns.py").write_text(
            "from dagnet.assets import Resources, asset\n\n\n"
            '@asset(tags=["daily"], resources=Resources(gpu=0.5, gpu_memory="8Gi"))\n'
            'def returns(ctx):\n    """Count returns."""\n    return 5\n'
        )
        invoke("publish", "--snapshot", "sized", *scope)
        # Only the intervening named publications still have the group after this change.
        (project / "orchestration/job_groups/nightly_job_group.toml").unlink()
        publish_default()
        stop(location_process)
        sized = ("job:orders_job", "--snapshot", "sized", "--json", *scope)
        needs = json.loads(invoke("plan", *sized))
        assert needs["resources"] == {"asset:returns": {"gpu": 0.5, "gpu_memory": "8Gi"}}, needs
        assert needs["unplaceable"] == ["asset:returns"], needs
        scoped = json.loads(invoke("plan", *sized, "--resources", "gpu=1@orders_job", "--resources", "gpu_memory=4Gi@returns"))
        assert scoped["resources"]["asset:returns"] == {"gpu": 1, "gpu_memory": "4Gi"}, scoped
        assert scoped["resource_overrides"]["asset:orders"]["skipped"], scoped
        refused = run("build", *sized)
        assert refused.returncode and "requests resources" in refused.stderr, refused
        assert not db.execute("SELECT 1 FROM dgn_runs WHERE snapshot_id=?", (needs["snapshot_id"],)).fetchone()
        narrow = json.loads(invoke("plan", *sized, "--exclude", "asset:returns"))
        assert "asset:orders" in narrow["selection"] and not narrow.get("resources"), narrow
        assert not narrow.get("unplaceable"), narrow
        print("PASS selected resource requests before enqueue")
        newest = json.loads(invoke(*same))
        assert not newest["joined"] and newest["run_id"] != pinned["run_id"], newest
        plan = json.loads(invoke("plan", *same[1:]))
        assert plan["generation"] == db.execute(
            "SELECT MAX(generation) FROM dgn_publications WHERE name='my_branch'"
        ).fetchone()[0], plan
        assert plan["selection"] == ["asset:orders", "asset:returns"], plan
        named = launch(
            {**manual, "run_id": str(uuid4()), "snapshot": "my_branch", "select": ["job:orders_job,kind:asset"], "exclude": []},
            "/api/control/runs/plan",
        )
        assert named[0] == 200 and named[1]["selection"] == ["asset:orders", "asset:returns", "check:counted"], named
        assert plan["joins"] == newest["run_id"], plan
        config.write_text(launched)
        stop(server)
        server, _ = start("server", "--config", str(config))
        wait_for(lambda: serving(origin), server)
        finished = "SELECT snapshot_id FROM dgn_runs WHERE run_id=? AND status='success'"
        wait_for(lambda: db.execute(finished, (newest["run_id"],)).fetchone(), server, seconds=150)
        wait_for(lambda: db.execute(finished, (pinned["run_id"],)).fetchone(), server, seconds=150)
        ended(waiting_group["run_id"], "success")
        assert db.execute(
            "SELECT job_key, snapshot_id FROM dgn_runs WHERE parent_run_id=? ORDER BY job_key",
            (waiting_group["run_id"],),
        ).fetchall() == [("counted_job", snapshot), ("orders_only_job", snapshot)]
        print("PASS default group skips named publications")
        on = {
            run: db.execute(
                "SELECT p.generation FROM dgn_runs r JOIN dgn_publications p ON p.snapshot_id=r.snapshot_id WHERE r.run_id=?",
                (run,),
            ).fetchone()[0]
            for run in (waiting["run_id"], pinned["run_id"], newest["run_id"])
        }
        assert on[pinned["run_id"]] == on[waiting["run_id"]] < on[newest["run_id"]], on
        print("PASS publish --pin-queued keeps waiting runs")
        print("PASS plan --snapshot")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("suite", nargs="?", choices=("install", "remote"))
    suite = parser.parse_args().suite
    if suite != "remote":
        main()
        main("sweep")
        main("job_concurrency_limits")
        main("inventory")
    if suite != "install":
        main("remote")
        main("placement")
    if suite != "remote":
        for case in ("cold", "warm", "asset", "intact", "between", "selection", "retry", "rebuild", "failed_rebuild", "changed_plan", "concurrent_writer", "missing_rebuild", "resources", "retry_resources"):
            main(case)
