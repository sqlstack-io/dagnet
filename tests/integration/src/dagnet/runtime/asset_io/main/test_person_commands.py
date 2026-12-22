"""Person commands use the shared client before project discovery."""

import subprocess
import sys
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import InvalidCase


@pytest.mark.parametrize(
    "test_case",
    [
        InvalidCase("browser", "login --no-browser", "login failed"),
        InvalidCase("status", "login status", "login failed"),
        InvalidCase("logout", "logout", "logout failed"),
    ],
    ids=lambda case: case.description,
)
def test_given_an_invalid_origin_when_using_person_commands_then_no_project_is_loaded(
    tmp_path: Path, test_case: InvalidCase
) -> None:
    (tmp_path / "dagnet_project.toml").write_text("broken [")
    result: subprocess.CompletedProcess[str] = subprocess.run(
        [
            str(Path(sys.executable).with_name("dgn")),
            *test_case.item.split(),
            "--server",
            "https://orders.example.com/invalid",
        ],
        cwd=tmp_path,
        capture_output=True,
        text=True,
    )
    assert result.returncode == 1
    assert result.stdout == ""
    assert test_case.expected_error in result.stderr
    assert "origin without credentials, path, query or fragment" in result.stderr
    assert not (tmp_path / ".dagnet").exists()
