"""Run manually from this directory:

uv run --no-project --with requests run.py RUN_ID HEAD_SHA --key-env NAME --start

Requires gh authentication and RUNPOD_API_URL (v2). Pass only the name of
the environment variable holding the RunPod credential, never its value. Omit
--start for a read-only preflight. Use only a reviewed DagNet workflow run:
the pod executes its Linux x86_64 wheel. One paid community GPU, no volumes.
"""

import argparse
import base64
import datetime as dt
import json
import os
import re
import signal
import subprocess
import time
import uuid
import zlib
from pathlib import Path

import requests

HERE = Path(__file__).parent
session = requests.Session()


def artifact(run, *, sha):
    token = subprocess.check_output(["gh", "auth", "token"], text=True).strip()

    def get(path):
        response = requests.get(
            f"https://api.github.com/repos/sqlstack-io/dagnet/actions/{path}",
            headers={"Authorization": f"Bearer {token}"},
            allow_redirects=False,
            timeout=20,
        )
        response.raise_for_status()
        return response

    if get(f"runs/{run}").json()["head_sha"] != sha:
        raise ValueError("workflow head differs from requested commit")
    (item,) = [
        a
        for a in get(f"runs/{run}/artifacts").json()["artifacts"]
        if a["name"] == "dist-wheel-linux-x86_64" and not a["expired"]
    ]
    url = get(f"artifacts/{item['id']}/zip").headers["Location"]
    digest = item["digest"]
    if not url.startswith("https://") or not digest.startswith("sha256:"):
        raise ValueError("expected HTTPS artifact with SHA-256 digest")
    print(sha, item["id"], digest)
    return {"WHEEL_URL": url, "WHEEL_DIGEST": digest.removeprefix("sha256:")}


def api(path, *, method="GET", **kwargs):
    base = os.environ["RUNPOD_API_URL"].rstrip("/")
    if base != "https://api.runpod.io/v2":
        raise ValueError("expected RunPod v2 API")
    response = session.request(
        method,
        base + path,
        allow_redirects=False,
        timeout=15,
        **kwargs,
    )
    if method == "POST" and not 200 <= response.status_code < 300:
        # Cleanup may itself fail when the provider never assigned a pod ID.
        # A validation error can echo the signed wheel URL or the submitted env.
        try:
            body = response.json()
        except ValueError:
            body = None
        reason = {}
        if isinstance(body, dict):
            credential = session.headers["Authorization"].removeprefix("Bearer ")
            for field in ("detail", "message", "title", "error"):
                value = body.get(field)
                if isinstance(value, str):
                    value = value.replace(credential, "[redacted]")
                    value = value.replace(kwargs["json"]["env"]["PROBE"], "[redacted]")
                    reason[field] = re.sub(r"https?://\S+", "[redacted]", value)[:512]
        print(f"POST {path} HTTP {response.status_code}: {reason!r}", flush=True)
    response.raise_for_status()
    if response.is_redirect:
        raise ValueError("unexpected API redirect")
    return response


def cleanup(name, *, pod_id):
    # A timed-out POST can still have created a pod. Never repeat the POST.
    for _ in range(6):
        try:
            if not pod_id:
                pods = api("/pods").json()["pods"]
                pod_id = next((p["id"] for p in pods if p["name"] == name), None)
            if pod_id:
                path = f"/pods/{pod_id}"
                try:
                    api(path, method="DELETE")
                except requests.RequestException:
                    pass  # Even a lost DELETE response needs verification.
                try:
                    api(path)
                except requests.HTTPError as error:
                    if error.response.status_code == 404 and not any(
                        p["id"] == pod_id for p in api("/pods").json()["pods"]
                    ):
                        print("Confirmed deleted", pod_id, flush=True)
                        return
        except requests.RequestException:
            pass
        time.sleep(2)
    raise RuntimeError(f"Check pod {pod_id or name}: deletion unconfirmed")


def watch(pod_id):
    seen = set()
    while True:
        try:
            with api(
                f"/pods/{pod_id}/logs?source=container&tail=200", stream=True
            ) as logs:
                for event in logs.iter_lines(chunk_size=1):
                    if not event.startswith(b"data:"):
                        continue
                    line = json.loads(event[5:])["line"].strip()
                    if not line.startswith("DGN-SMOKE ") or line in seen:
                        continue
                    seen.add(line)
                    print(line[:200], flush=True)
                    if line.startswith("DGN-SMOKE FAIL"):
                        raise RuntimeError("inventory failed")
                    if line == "DGN-SMOKE PASS":
                        return
        except requests.RequestException:
            pass  # Container logs may not be ready yet.
        if api(f"/pods/{pod_id}").json()["status"] in {"EXITED", "ERROR", "TERMINATED"}:
            raise RuntimeError("pod ended without a result")
        time.sleep(2)


def interrupt(*_):
    raise SystemExit("DGN-SMOKE FAIL interrupted or timed out")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=int)
    parser.add_argument("sha")
    parser.add_argument("--key-env", required=True, metavar="NAME")
    parser.add_argument("--max-rate", type=float, default=0.13, help="USD per hour")
    parser.add_argument("--start", action="store_true")
    args = parser.parse_args()
    if not 0 < args.max_rate <= 0.22:
        parser.error("expected a positive maximum rate up to $0.22/hour")
    if os.getenv("CI"):
        raise SystemExit("manual use only")
    credential = os.environ.get(args.key_env)
    if not credential:
        raise SystemExit("Set the credential environment variable first")
    session.headers["Authorization"] = "Bearer " + credential
    if (
        api("/pods").json()["pods"]
        or api("/billing/balance").json()["balanceAmount"] <= 1
    ):
        raise RuntimeError("expected no existing pods and sufficient credit")
    env = artifact(args.run, sha=args.sha)
    catalog = api(
        "/catalog/gpus?include=AVAILABILITY&product=POD&cloud=COMMUNITY&count=1"
    ).json()
    candidates = [
        g
        for g in catalog["gpus"]
        if g["community"]
        and g["manufacturer"] == "NVIDIA"
        # Two 4 GiB clients plus driver and context memory.
        and g["memory"] > 8
        and g["availability"] in {"LOW", "MEDIUM", "HIGH"}
        and 0 < (g["price"]["community"] or 0) <= args.max_rate
    ]
    if not candidates:
        raise RuntimeError("GPU unavailable within budget")
    gpu = min(candidates, key=lambda g: (g["memory"], g["price"]["community"]))
    rate = gpu["price"]["community"]
    print("Selected", gpu["id"], gpu["memory"], "GiB at", rate, "USD/hour")
    env["EXPECTED_GPU"] = gpu["id"]
    env["EXPECTED_GIB"] = str(gpu["memory"])
    env["PROBE"] = base64.b64encode(
        zlib.compress((HERE / "inventory.py").read_bytes())
    ).decode()
    env["NVIDIA_DRIVER_CAPABILITIES"] = "compute,utility"
    name = "inventory-" + uuid.uuid4().hex[:16]
    stop = dt.datetime.now(dt.timezone.utc) + dt.timedelta(minutes=15)
    body = dict(
        name=name,
        cloud="COMMUNITY",
        gpu=dict(id=gpu["id"], count=1),
        image="python:3.12-slim",
        disk=5,
        ports=[],
        startSsh=False,
        startJupyter=False,
        restarts=dict(policy="NEVER", terminateOnExit=True),
        stopAt=stop.strftime("%Y-%m-%dT%H:%M:%SZ"),
        entrypoint=["python", "-u", "-c"],
        cmd=[(HERE / "boot.py").read_text()],
        env=env,
    )
    if not args.start:
        print("Preflight passed. No pod created.")
        return
    print("Creating", name, "stopAt", body["stopAt"], flush=True)
    pod_id = None
    for sig in (signal.SIGTERM, signal.SIGALRM, signal.SIGINT):
        signal.signal(sig, interrupt)
    try:
        signal.alarm(420)
        pod = api("/pods", method="POST", json=body).json()
        pod_id = pod["id"]
        print("Created", pod_id, pod["cost"], "USD/hour", flush=True)
        if pod["cloud"] != "COMMUNITY" or not 0 < pod["cost"] <= rate:
            raise RuntimeError("unexpected GPU rate")
        watch(pod_id)
    finally:
        signal.alarm(0)
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        signal.signal(signal.SIGINT, signal.SIG_IGN)
        cleanup(name, pod_id=pod_id)


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        raise SystemExit(f"DGN-SMOKE FAIL {error}") from None
