import os
import subprocess
from pathlib import Path

import pytest

from dagnet.resources._helpers.devices import nvidia
from dagnet.resources.classes.host_inventory import HostInventory
from dagnet.resources.exceptions import InventoryError
from tests.unit.src.dagnet.resources.classes._test_types import (
    DeviceMaskTestCase,
    ProbePathTestCase,
)


@pytest.mark.skipif(os.name != "posix", reason="Unix file permissions")
@pytest.mark.parametrize(
    "test_case",
    [
        ProbePathTestCase("shared folder", ".", "operator-only"),
        ProbePathTestCase("shared file", "board.py", "operator-only"),
    ],
    ids=lambda case: case.description,
)
def test_given_shared_path_when_loading_then_refuse_before_import(
    tmp_path: Path,
    test_case: ProbePathTestCase,
) -> None:
    source: Path = tmp_path / "board.py"
    source.write_text('raise AssertionError("imported")')
    (tmp_path / test_case.path).chmod(0o777)
    with pytest.raises(InventoryError, match=test_case.expected_message):
        HostInventory(paths=[str(tmp_path)], labels={})


@pytest.mark.parametrize(
    "test_case",
    [
        DeviceMaskTestCase("empty mask", "", []),
        DeviceMaskTestCase("invalid index stops enumeration", "1,-1,0", ["GPU-bbbb"]),
        DeviceMaskTestCase("unique prefix", "GPU-aaa", ["GPU-aaaa"]),
        DeviceMaskTestCase("ambiguous prefix", "GPU-a", []),
    ],
    ids=lambda case: case.description,
)
def test_given_cuda_mask_when_probing_then_report_visible_devices(
    monkeypatch: pytest.MonkeyPatch,
    test_case: DeviceMaskTestCase,
) -> None:
    def query(command: list[str], **kwargs: object) -> subprocess.CompletedProcess[str]:
        return subprocess.CompletedProcess(
            command,
            0,
            "0, GPU-aaaa, A, 512, 256\n1, GPU-bbbb, B, 768, 512\n2, GPU-abcd, C, 128, 64\n",
        )

    monkeypatch.setenv("CUDA_VISIBLE_DEVICES", test_case.mask)
    monkeypatch.setattr(subprocess, "run", query)
    assert [unit.unit_id for unit in nvidia()] == test_case.expected_devices
