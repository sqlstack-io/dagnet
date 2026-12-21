"""Simulate a device inventory; the real scheduler and launcher bind the task."""

import json
import os
import subprocess
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.resources.main._test_types import OverrideCase


@pytest.mark.skipif(os.name != "posix", reason="Uses a shell inventory fixture")
@pytest.mark.parametrize(
    "test_case",
    [OverrideCase("restricted inventory", ("gpu_memory=8Gi",), "GPU-second")],
    ids=lambda case: case.description,
)
def test_given_two_matching_devices_when_only_one_is_visible_then_bind_it_before_import(
    project: list[str],
    tmp_path: Path,
    test_case: OverrideCase,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    probe: Path = tmp_path / "nvidia-smi"
    probe.write_text(
        "#!/bin/sh\n"
        "echo 'GPU-first, NVIDIA A100, 40960, 40960'\n"
        "echo 'GPU-second, NVIDIA A100, 20480, 10240'\n"
    )
    probe.chmod(0o700)
    monkeypatch.setenv("PATH", str(tmp_path) + os.pathsep + os.environ["PATH"])
    monkeypatch.setenv("CUDA_VISIBLE_DEVICES", "GPU-second,GPU-absent")
    (tmp_path / "project.py").write_text("""
import os
from dagnet import asset, Resources

device = os.environ["CUDA_VISIBLE_DEVICES"]

@asset(resources=Resources(gpu=1, selector={"gpu.model": ["A100"]}))
def orders(ctx):
    return device
""")
    project[1] = "build"
    command: list[str] = [*project, "--resources", *test_case.options]
    result: dict = json.loads(subprocess.check_output(command))
    prefix: Path = tmp_path / "outputs/artifacts/orders" / f"v={result['run_id']}"
    assert json.loads((prefix / "value.json").read_text()) == test_case.expected_value
    monkeypatch.setenv("CUDA_VISIBLE_DEVICES", "")
    denied: subprocess.CompletedProcess = subprocess.run(
        command, text=True, capture_output=True
    )
    assert denied.returncode == 1
    assert "Cannot place orders" in denied.stderr
    assert not denied.stdout
