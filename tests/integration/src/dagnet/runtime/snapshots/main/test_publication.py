"""Exercise the installed publisher, server and location with a frozen checkout."""

import json
import os
import secrets
import sqlite3
import subprocess
import sys
import time
from contextlib import ExitStack
from pathlib import Path
from uuid import uuid4

import pytest
from dagnet._native import PublicationClient

from tests.integration.src.dagnet.runtime.snapshots.main._test_types import CheckoutCase
from tests.integration.src.dagnet.runtime.snapshots.main.helpers import checkout


@pytest.mark.parametrize(
    "test_case",
    [
        CheckoutCase("branch", "orders/fix-X", None, "orders_fix_x"),
        CheckoutCase("plain", "inventory", None, "inventory"),
    ],
    ids=lambda case: case.description,
)
def test_given_two_snapshots_when_compilation_fails_then_keep_both_generations(
    tmp_path: Path,
    test_case: CheckoutCase,
) -> None:
    project: Path = tmp_path / "checkout"
    checkout(project, test_case.branch)
    cli: Path = Path(sys.executable).with_name("dgn")
    location: str = str(uuid4())
    keys: dict = {k: secrets.token_hex() for k in ("SESSION", "DEPLOY", "LOCATION")}
    shared: Path = tmp_path / "shared"
    settings = (
        f'location_id="{location}"\nartifact_store="{shared.as_uri()}"\n'
        'location_token_env="LOCATION"\nsession_env="SESSION"\ndeploy_key_env="DEPLOY"\n'
    )
    (tmp_path / "server.toml").write_text(
        'listen="127.0.0.1:0"\ndatabase="control.db"\n'
        f"[targets.dev]\nallow_named_snapshots=true\n{settings}[targets.restricted]\n{settings}"
    )
    (tmp_path / "location.toml").write_text(
        f'[targets.dev]\nartifact_store="{shared.as_uri()}"'
    )
    with ExitStack() as stack:
        server: subprocess.Popen = stack.enter_context(
            subprocess.Popen(
                [cli, "server"],
                cwd=tmp_path,
                env={**os.environ, **keys},
                stdout=subprocess.PIPE,
                text=True,
            )
        )
        stack.callback(server.kill)
        address: str = server.stdout.readline().strip()
        assert address.startswith("Listening on ")
        origin: str = "http://" + address.split()[-1]
        env: dict = dict(
            os.environ,
            DGN_LOCATION_ID=location,
            DGN_TARGET="dev",
            DGN_SERVER_URL=origin,
        )
        compiler: subprocess.Popen = stack.enter_context(
            subprocess.Popen(
                [cli, "location", "--target", "dev"],
                cwd=tmp_path,
                env=dict(env, DGN_LOCATION_TOKEN=keys["LOCATION"]),
            )
        )
        stack.callback(compiler.kill)

        def publish(
            *args: str, expected: str, key: str = "SESSION", fails: bool = False
        ) -> None:
            result: subprocess.CompletedProcess = subprocess.run(
                [cli, "publish", *args],
                cwd=project,
                capture_output=True,
                text=True,
                timeout=60,
                env=dict(
                    env,
                    DGN_SESSION=keys["SESSION"],
                    DGN_DEPLOY_KEY=keys[key],
                ),
            )
            assert result.returncode == int(fails), result.stderr
            assert expected in (result.stderr + result.stdout)

        publish("--snapshot", "default", expected="403 Forbidden", fails=True)
        publish("--target", "restricted", expected="allow_named_snapshots", fails=True)
        publish(expected=f"{test_case.expected_value}, generation 1")
        (bundle,) = (shared / "bundles").iterdir()
        modified: int = bundle.stat().st_mtime_ns
        publish(expected=f"{test_case.expected_value}, generation 2")
        publish("--snapshot", "default", key="DEPLOY", expected="default, generation 1")
        assert list((shared / "bundles").iterdir()) == [bundle]
        assert bundle.stat().st_mtime_ns == modified
        (project / "orchestration/jobs/orders.toml").write_text('select="missing"')
        publish(expected="Unknown asset selector", fails=True)
        client: PublicationClient = PublicationClient(
            origin, keys["SESSION"], location, "dev"
        )
        for name, generation in (("default", 1), (test_case.expected_value, 2)):
            row: dict = json.loads(client.request([name, "current"]))
            assert row["generation"] == generation
            source: dict = json.loads(row["source"])
            assert source["dirty"] and source["branch"] == test_case.branch
            assert ("roles" in json.loads(row["compiled"])["declarations"]) == (
                name == "default"
            )
    assert len(list((shared / "bundles").iterdir())) == 2
    with sqlite3.connect(tmp_path / "control.db") as db:
        db.execute("UPDATE dgn_publications SET completed_ms=0")
        db.execute("UPDATE dgn_current_snapshots SET last_used_ms=0")
    with ExitStack() as cleanup:
        restarted: subprocess.Popen = cleanup.enter_context(
            subprocess.Popen(
                [cli, "server"],
                cwd=tmp_path,
                env={**os.environ, **keys},
                stdout=subprocess.PIPE,
                text=True,
            )
        )
        cleanup.callback(restarted.kill)
        assert restarted.stdout.readline().startswith("Listening on ")
        deadline: float = time.monotonic() + 5
        while (
            len(list((shared / "bundles").iterdir())) > 1
            and time.monotonic() < deadline
        ):
            time.sleep(0.05)
        assert list((shared / "bundles").iterdir()) == [bundle]
        with sqlite3.connect(tmp_path / "control.db") as db:
            assert db.execute("SELECT name FROM dgn_current_snapshots").fetchall() == [
                ("default",)
            ]
