"""A group member's build decides its nodes from how its upstream members' nodes ended, as one build would, as SQLBuild's partial policy does."""

import json
import subprocess
import sys
from pathlib import Path
from uuid import uuid4

import pytest
from uuid6 import uuid7

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import (
    GroupUpstreamCase,
)

RUN_PROCESS: str = (
    "import sys,json; from dagnet.cli.main.dgn import dgn; "
    "sys.exit(dgn(claim=json.loads(sys.argv.pop(1))))"
)


@pytest.mark.parametrize(
    "test_case",
    [
        GroupUpstreamCase(
            description="an upstream member failed orders",
            upstream_outcomes=[{"node_key": "asset:orders", "outcome": "failed"}],
            expected_outcomes={
                "asset:summary": "skipped",
                "asset:products": "success",
                "check:counted": "failed",
            },
        ),
        GroupUpstreamCase(
            description="an upstream member built orders",
            upstream_outcomes=[{"node_key": "asset:orders", "outcome": "succeeded"}],
            expected_outcomes={
                "asset:summary": "success",
                "asset:products": "success",
                "check:counted": "success",
            },
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_a_group_member_when_an_upstream_member_failed_then_only_its_downstream_nodes_are_held_back(
    tmp_path: Path, test_case: GroupUpstreamCase
) -> None:
    nodes: Path = tmp_path / "python/nodes"
    nodes.mkdir(parents=True)
    jobs: Path = tmp_path / "orchestration/jobs"
    jobs.mkdir(parents=True)
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text(
        'default_target = "dev"\n[targets.dev]\nartifact_store = "file://outputs"\n'
    )
    (jobs / "after_job.toml").write_text(
        'name = "after_job"\ndescription = "After orders."\nselect = "summary products counted"\n'
    )
    (nodes / "orders.py").write_text("""
from dagnet.assets import asset
from dagnet.checks import check

@asset()
def orders(ctx):
    return ctx.result(payload=7)

@asset(depends_on=orders)
def summary(ctx):
    return ctx.result_of(orders).payload + 1

@asset()
def products(ctx):
    return 3

@check(depends_on=orders)
def counted(ctx):
    return ctx.result_of(orders).payload == 7
""")
    dgn: list[str] = [str(Path(sys.executable).with_name("dgn")), "--project-dir", str(tmp_path)]
    subprocess.run([*dgn, "build", "--select", "orders", "--json"], capture_output=True, check=True)
    claim: dict = {
        "run_id": str(uuid4()),
        "artifact_run_id": str(uuid7()),
        "selection": ["asset:summary", "asset:products", "check:counted"],
        "target": "dev",
        "job_key": "after_job",
        "snapshot": None,
        "upstream_outcomes": test_case.upstream_outcomes,
    }
    # The standalone input has no managed fingerprint. Held nodes never ask for a reply.
    replies: list[dict] = [
        {"node_key": "asset:products", "answer": {"source_run_id": claim["run_id"], "inputs": {}}},
        {"node_key": "asset:summary", "answer": {}},
        {"node_key": "asset:summary", "answer": {"source_run_id": claim["run_id"], "inputs": {"orders": None}}},
    ]
    member: subprocess.CompletedProcess[str] = subprocess.run(
        [
            sys.executable,
            "-c",
            RUN_PROCESS,
            json.dumps(claim),
            "build",
            "--target",
            "dev",
            "--select",
            "job:after_job",
        ],
        input="".join(json.dumps(reply) + "\n" for reply in replies),
        capture_output=True,
        text=True,
        cwd=tmp_path,
    )
    # The report's live lines come first; the outcomes are its last line.
    outcomes: str = (member.stdout or "{}").splitlines()[-1]
    assert json.loads(outcomes) == test_case.expected_outcomes, member.stderr
