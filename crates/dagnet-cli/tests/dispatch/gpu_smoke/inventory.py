import csv
import json
import os
import re
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.request as u
import uuid
from datetime import UTC, datetime, timedelta
from pathlib import Path

from dagnet.cli.constants import LOCATION_TOKEN_ENV
from dagnet.resources.classes.host_inventory import HostInventory


def line(*args):
    print("DGN-SMOKE", *args, flush=True)


def cli(*args):
    return subprocess.check_output([dgn, *args], text=True, timeout=15).strip()


dgn = Path(sys.executable).with_name("dgn")
line(cli("--version"))
result = subprocess.check_output(
    [
        "nvidia-smi",
        "--query-gpu=index,uuid,name,memory.total,memory.free",
        "--format=csv,noheader,nounits",
    ],
    text=True,
)
rows = list(csv.reader(result.splitlines(), skipinitialspace=True))
assert len(rows) == 1
index, device, model, total, free = rows[0]
line("nvidia-smi", model, total, free, "MiB")
expected = int(os.environ.pop("EXPECTED_GIB")) * 1024
assert (
    model == os.environ.pop("EXPECTED_GPU")
    and expected * 0.92 <= int(total) <= expected
)


def compare(units):
    gpu = [x for x in units if x["kind"] == "gpu"]
    assert len(gpu) == 1
    g = gpu[0]
    assert g["unit_id"] == device and g["attributes"]["model"] == model
    assert not g["divisible"] and g["memory_bytes"] == int(total) * 2**20
    assert 0 <= g["live_free_bytes"] <= g["memory_bytes"]
    line(
        "matches", model, g["memory_bytes"], g["live_free_bytes"], "bytes, indivisible"
    )


inv = HostInventory(paths=[], labels={})
units = json.loads(inv.read())
compare(units)
os.environ["CUDA_VISIBLE_DEVICES"] = ""
assert not [x for x in json.loads(inv.read()) if x["kind"] == "gpu"]
os.environ["CUDA_VISIBLE_DEVICES"] = device
compare(json.loads(inv.read()))
del os.environ["CUDA_VISIBLE_DEVICES"]
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    project = root / "orders"
    project.mkdir()
    os.chdir(project)
    os.environ.update(HOME=tmp, DAGNET_CONTROL_DATABASE_URL=str(root / "state.sqlite"))
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    origin = f"http://127.0.0.1:{port}"
    Path("pyproject.toml").write_text(
        '[project]\nname="orders"\nversion="0.1.0"\nrequires-python=">=3.12"\ndependencies=[]\n'
    )
    Path("uv.lock").write_text(
        'version=1\nrevision=3\nrequires-python=">=3.12"\n[[package]]\n'
        'name="orders"\nversion="0.1.0"\nsource={virtual="."}\n'
    )
    Path("dagnet_project.toml").write_text(
        'default_target="local"\n[targets.local]\nartifact_store="file://.dagnet/orders"\n'
        f'[targets.local.control]\nserver="{origin}"\nallow_http_login=true\n'
    )
    Path("orchestration/jobs").mkdir(parents=True)
    Path("orchestration/jobs/orders.toml").write_text(
        'name="orders"\ndescription="Verify the device."\nselect="tag:daily"\n'
    )
    Path("python/nodes").mkdir(parents=True)
    Path("python/nodes/orders.py").write_text(f'''import ctypes as c
import os, uuid
from pathlib import Path
from dagnet.assets import Resources, asset

visible = os.getenv("CUDA_VISIBLE_DEVICES")

@asset(tags=["daily"], resources=Resources(gpu=1))
def orders(ctx):
    """Write a byte pattern to the leased GPU and read it back."""
    assert ctx.resources.gpu == 1
    driver = c.CDLL("libcuda.so.1")
    def call(name, *args):
        result = getattr(driver, name)(*args)
        if result: raise RuntimeError((name, result))
    call("cuInit", 0)
    count = c.c_int()
    call("cuDeviceGetCount", c.byref(count))
    assert count.value == 1
    dev = c.c_int()
    call("cuDeviceGet", c.byref(dev), 0)
    raw = c.create_string_buffer(16)
    call("cuDeviceGetUuid", raw, dev)
    actual = "GPU-" + str(uuid.UUID(bytes=raw.raw))
    assert visible == actual
    context = c.c_void_p()
    call("cuCtxCreate_v2", c.byref(context), 0, dev)
    try:
        ptr = c.c_uint64()
        call("cuMemAlloc_v2", c.byref(ptr), c.c_size_t(256))
        call("cuMemsetD8_v2", ptr, 37, c.c_size_t(256))
        output = c.create_string_buffer(256)
        call("cuMemcpyDtoH_v2", output, ptr, c.c_size_t(256))
        assert output.raw == bytes([37])*256
        call("cuMemFree_v2", ptr)
    finally:
        call("cuCtxDestroy_v2", context)
    Path({str(root / "device")!r}).write_text(actual)
    return actual

@asset(tags=["daily"])
def products(ctx):
    """Check the unsized sibling."""
    assert ctx.resources.gpu == 0 and visible is None
    Path({str(root / "sibling")!r}).touch()
    return 1

@asset(tags=["daily"], resources=Resources(gpu=0.5))
def fraction(ctx):
    """Check fractional placement before execution."""
    raise AssertionError("exclusive device")
''')
    loc = json.loads(cli("admin", "create-location", "orders", "--json"))["location_id"]
    config = root / "server.toml"
    config.write_text(f'''[server]
host="127.0.0.1"
port={port}
allow_http_login=true
[targets.local]
artifact_store="{(root / "objects").as_uri()}"
[[launchers.local]]
location="orders"
target="local"
server_url="{origin}"
max_workers=1
project_dir="{project}"
executable="{dgn}"
[trusted_proxy]
origin="{origin}"
username_header="X-Dagnet-User"
trusted_peers=["127.0.0.1"]
''')
    processes = []

    def start(*args, env=None):
        log = root / args[0]
        with log.open("w") as output:
            proc = subprocess.Popen([dgn, *args], env=env, stdout=output, stderr=output)
        processes.append(proc)
        return proc

    server = start("server", "--config", config)
    try:
        headers = {
            "X-Dagnet-User": "orders",
            "Origin": origin,
            "Content-Type": "application/json",
        }

        def api(path, body=None):
            data = None if body is None else json.dumps(body).encode()
            with u.urlopen(
                u.Request(origin + "/api/" + path, data=data, headers=headers),
                timeout=10,
            ) as reply:
                return json.load(reply) if reply.status != 204 else None

        def approve(args, pattern, route, decision):
            process = start(*args)
            for _ in range(150):
                match = re.search(pattern, (root / args[0]).read_text())
                if match:
                    api("auth/cli/" + route, decision(match[1]))
                    assert process.wait(timeout=30) == 0
                    return
                assert process.poll() is None
                time.sleep(0.1)
            raise TimeoutError(args[0])

        for _ in range(100):
            assert server.poll() is None
            try:
                u.urlopen(
                    u.Request(origin + "/api/admin/people", headers=headers), timeout=1
                )
            except u.HTTPError as e:
                if e.code == 403:
                    break
            except u.URLError:
                pass
            time.sleep(0.2)
        with sqlite3.connect(root / "state.sqlite") as db:
            person = db.execute(
                "SELECT principal_id FROM dgn_principals WHERE name='orders'"
            ).fetchone()[0]
        cli("admin", "grant-admin", person)
        request = u.Request(
            f"{origin}/api/locations/{loc}/targets/local/capacity", headers=headers
        )
        with u.urlopen(request, timeout=3) as r:
            capacity = json.load(r)
        compare(capacity)
        assert (
            next(x for x in capacity if x["kind"] == "gpu")["enforcement"]
            == "admission"
        )
        cpu = next(x for x in capacity if x["kind"] == "cpu")
        assert cpu["enforcement"] == "watchdog"
        line(
            "API",
            cpu["total_capacity"],
            "cores",
            cpu["memory_bytes"],
            "bytes RAM, watchdog",
        )
        approve(
            ["login", "--no-browser"],
            r"/auth/cli#(\S+)",
            "approve",
            lambda code: {"browser_code": code, "approve": True},
        )
        scope = ["--server", origin, "--location-id", loc, "--target", "local"]
        token = json.loads(
            cli(
                "admin",
                "issue-location-token",
                loc,
                "--expires-at",
                (datetime.now(UTC) + timedelta(hours=1)).isoformat(),
                "--json",
            )
        )["bearer"]
        start(
            "location", "serve", *scope, env={**os.environ, LOCATION_TOKEN_ENV: token}
        )
        approve(
            ["publish", "--snapshot", "default", "--no-browser", *scope],
            r"#publish:(\S+)",
            "publication/decision",
            lambda code: [code, True],
        )
        run = str(uuid.uuid4())
        request = dict(
            run_id=run,
            location_id=loc,
            target="local",
            job_key="orders",
            reason="smoke",
            priority=0,
        )
        plan = api("control/runs/plan", request)
        assert plan["unplaceable"] == ["asset:fraction"]
        line("Plan refused gpu=0.5")
        api("control/runs", dict(request, exclude=["asset:fraction"]))
        for _ in range(150):
            events = api(f"control/locations/{loc}/targets/local/runs/{run}/events")
            if any(e["event_type"] == "run_finished" for e in events):
                break
            time.sleep(0.2)
        assert any(
            e["event_type"] == "run_finished" and e["outcome"] == "success"
            for e in events
        ), events
        assert (root / "sibling").exists() and (root / "device").read_text() == device
        leased, released = [
            e for e in events if e["event_type"].startswith("node_resource_")
        ]
        assert (
            leased["event_type"] == "node_resource_leased"
            and released["event_type"] == "node_resource_released"
        )
        assert (
            leased["lease_id"] == released["lease_id"]
            and released["reason"] == "success"
        )
        for event in (leased, released):
            assert (
                event["node_key"] == "asset:orders"
                and event["unit_id"] == device
                and event["amount_microunits"] == 1000000
            )
        line(
            "CUDA_VISIBLE_DEVICES = CUDA UUID = leased and released",
            device,
            "256 bytes verified; unsized sibling succeeded",
        )
    finally:
        for process in reversed(processes):
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=6)
