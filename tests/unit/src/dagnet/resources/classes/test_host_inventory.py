import json
import os
import subprocess
from contextlib import ExitStack
from pathlib import Path

import pytest

from dagnet.resources._helpers import mps
from dagnet.resources._helpers.devices import nvidia
from dagnet.resources.classes.host_inventory import HostInventory
from dagnet.resources.exceptions import InventoryError
from tests.unit.src.dagnet.resources.classes._test_types import (
    BindingTestCase,
    DeviceMaskTestCase,
    ProbePathTestCase,
    SharingTestCase,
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


@pytest.mark.parametrize(
    "test_case",
    [
        SharingTestCase("exclusive", "exclusive", {"GPU-a"}, []),
        SharingTestCase("daemon unavailable", "mps", set(), []),
        SharingTestCase("only second card connected", "mps", {"GPU-b"}, ["GPU-b"]),
    ],
    ids=lambda case: case.description,
)
def test_given_mps_status_when_reading_inventory_then_share_only_connected_cards(
    monkeypatch: pytest.MonkeyPatch, test_case: SharingTestCase
) -> None:
    def query(command: list[str], **kwargs: object) -> subprocess.CompletedProcess[str]:
        return subprocess.CompletedProcess(
            command, 0, "0, GPU-a, A, 512, 256\n1, GPU-b, B, 768, 512\n"
        )

    monkeypatch.delenv("CUDA_VISIBLE_DEVICES", raising=False)
    monkeypatch.setattr(subprocess, "run", query)
    monkeypatch.setattr(mps, "probe", lambda: test_case.connected)
    host: HostInventory = HostInventory(paths=[], labels={}, sharing=test_case.sharing)
    units: dict[str, dict] = {unit["unit_id"]: unit for unit in json.loads(host.read())}
    assert not units["GPU-a"]["divisible"]
    assert units["GPU-b"]["divisible"] == ("GPU-b" in test_case.expected_shared)
    for device in test_case.expected_shared:
        assert units[device]["attributes"]["max_shares_per_gpu"] == "2"
        with ExitStack() as cleanup:
            lease: dict = dict(
                kind="gpu",
                unit_id=device,
                attributes=units[device]["attributes"],
                amount_microunits=250_000,
                memory_bytes=128 << 20,
            )
            assert host.bind(devices=[lease], cleanup=cleanup) == {
                "CUDA_VISIBLE_DEVICES": "GPU-b",
                "CUDA_MPS_ACTIVE_THREAD_PERCENTAGE": "25",
                "CUDA_MPS_PINNED_DEVICE_MEM_LIMIT": "GPU-b=128M",
            }


@pytest.mark.parametrize(
    "test_case",
    [
        BindingTestCase(
            "conflicting values",
            "board",
            "Conflicting device environment variable: BOARD",
            "BA",
        ),
        BindingTestCase("missing binder", "encoder", "No binder for encoder", "A"),
    ],
    ids=lambda case: case.description,
)
def test_given_binding_failure_when_preparing_then_unwind_all_devices(
    tmp_path: Path,
    test_case: BindingTestCase,
) -> None:
    log: Path = tmp_path / "released"
    (tmp_path / "board.py").write_text(
        f"""from dagnet.hardware import BoundEnvironment, LeaseBinder, ResourceLease, ResourceProbe
class BoardProbe(ResourceProbe):
    kind = "board"
    def probe(self): return []
class BoardBinder(LeaseBinder):
    kind = "board"
    def bind(self, lease: ResourceLease):
        return BoundEnvironment(env={{"BOARD": lease.unit_id}})
    def cleanup(self, lease):
        with open({str(log)!r}, "a") as released:
            released.write(lease.unit_id)
"""
    )
    host: HostInventory = HostInventory(paths=[str(tmp_path)], labels={})
    board: dict = dict(
        kind="board",
        unit_id="A",
        amount_microunits=1_000_000,
        memory_bytes=0,
        attributes={},
    )
    with (
        pytest.raises(InventoryError, match=test_case.expected_message),
        ExitStack() as cleanup,
    ):
        host.bind(
            devices=[board, board | {"unit_id": "B", "kind": test_case.second_kind}],
            cleanup=cleanup,
        )
    assert log.read_text() == test_case.expected_cleanup
