import csv
import json
import os
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.request as u
from pathlib import Path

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
assert "RTX 3070" in model and 7500 <= int(total) <= 8192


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
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    os.chdir(root)
    os.environ.update(HOME=tmp, DAGNET_CONTROL_DATABASE_URL=str(root / "state.sqlite"))
    (root / "dagnet_project.toml").write_text(
        'default_target="local"\n[targets.local]\nartifact_store="file://.dagnet/orders"\n'
    )
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    origin = f"http://127.0.0.1:{port}"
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
project_dir="{root}"
executable="{dgn}"
[trusted_proxy]
origin="{origin}"
username_header="X-Dagnet-User"
trusted_peers=["127.0.0.1"]
''')
    server = subprocess.Popen([dgn, "server", "--config", config])
    try:
        headers = {"X-Dagnet-User": "orders", "Origin": origin}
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
        assert all(x["enforcement"] == "admission" for x in capacity)
        cpu = next(x for x in capacity if x["kind"] == "cpu")
        line(
            "API",
            cpu["total_capacity"],
            "cores",
            cpu["memory_bytes"],
            "bytes RAM, admission",
        )
    finally:
        server.terminate()
        server.wait(timeout=6)
