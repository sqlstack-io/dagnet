"""Simulate a device inventory; the real scheduler and launcher bind the task."""

import json
import os
import subprocess
import sys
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


@pytest.mark.skipif(sys.platform != "linux", reason="Linux MPS")
@pytest.mark.parametrize(
    "test_case",
    [OverrideCase("quarter device", ("gpu=0.25",), "25")],
    ids=lambda case: case.description,
)
def test_given_fractional_gpu_when_daemon_is_available_then_bind_compute_and_memory(
    project: list[str],
    tmp_path: Path,
    test_case: OverrideCase,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    probe: Path = tmp_path / "nvidia-smi"
    probe.write_text("#!/bin/sh\necho 'GPU-first, NVIDIA A100, 40960, 40960'\n")
    probe.chmod(0o700)
    control: Path = tmp_path / "nvidia-cuda-mps-control"
    control.write_text("#!/bin/sh\nexit 1\n")
    control.chmod(0o700)
    monkeypatch.setenv("PATH", str(tmp_path) + os.pathsep + os.environ["PATH"])
    monkeypatch.setenv("CUDA_VISIBLE_DEVICES", "GPU-first")
    (tmp_path / "worker.toml").write_text(
        '[resources.nvidia]\nsharing="mps"\nmax_shares_per_gpu=4\n'
    )
    (tmp_path / "project.py").write_text("""
import os
from dagnet import asset, Resources

@asset(resources=Resources(gpu=1, gpu_memory="6Gi"))
def orders(ctx):
    return [os.environ["CUDA_MPS_ACTIVE_THREAD_PERCENTAGE"], os.environ["CUDA_MPS_PINNED_DEVICE_MEM_LIMIT"]]
""")
    project[1] = "build"
    command: list[str] = [*project, "--resources", *test_case.options]
    denied: subprocess.CompletedProcess = subprocess.run(
        command, capture_output=True, text=True
    )
    assert denied.returncode == 1 and "MPS control daemon" in denied.stderr
    control.write_text('#!/bin/sh\nread cmd && test "$cmd" = get_server_list\n')
    result: dict = json.loads(subprocess.check_output(command))
    prefix: Path = tmp_path / "outputs/artifacts/orders" / f"v={result['run_id']}"
    assert json.loads((prefix / "value.json").read_text()) == [
        test_case.expected_value,
        "GPU-first=6144M",
    ]
