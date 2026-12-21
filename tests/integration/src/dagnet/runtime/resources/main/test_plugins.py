"""Custom devices use the same grants and release path as the built-ins."""

import json
import subprocess
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.resources.main._test_types import OverrideCase


@pytest.mark.parametrize(
    "test_case",
    [OverrideCase("custom device", ("memory=512Mi",), "board-two")],
    ids=lambda case: case.description,
)
def test_given_a_worker_probe_when_an_asset_finishes_then_unbind_the_selected_device(
    project: list[str], tmp_path: Path, test_case: OverrideCase
) -> None:
    (tmp_path / "worker.toml").write_text("""
[resources]
paths = ["./devices"]
probes = ["auto", "fpga"]
binders = ["auto", "fpga"]
[resources.labels]
tier = "batch"
""")
    devices: Path = tmp_path / "devices"
    devices.mkdir()
    (devices / "boards.py").write_text("""
from contextlib import contextmanager
from pathlib import Path
from dagnet import LeaseBinder, ResourceProbe, ResourceUnit

class Boards(ResourceProbe):
    provider_name = "fpga"
    def probe(self):
        return [ResourceUnit(unit_id="board-" + name, kind="fpga", attributes={"model": name}) for name in ("one", "two")]

class BoardBinding(LeaseBinder):
    provider_name = "fpga"
    @contextmanager
    def bind(self, grants):
        grant, = grants
        assert grant.amount == 1
        try:
            yield {"BOARD_ID": grant.unit_id}
        finally:
            Path(__file__).with_name("released").write_text(grant.unit_id)
""")
    (tmp_path / "project.py").write_text("""
import os
from dagnet import asset, Resources

@asset(resources=Resources(extra={"fpga": 1}, selector={"fpga.model":["two"], "cpu.tier":["batch"]}))
def orders(ctx):
    return os.environ["BOARD_ID"]
""")
    project[1] = "build"
    result: dict = json.loads(
        subprocess.check_output([*project, "--resources", *test_case.options])
    )
    prefix: Path = tmp_path / "outputs/artifacts/orders" / f"v={result['run_id']}"
    assert json.loads((prefix / "value.json").read_text()) == test_case.expected_value
    assert (devices / "released").read_text() == test_case.expected_value
