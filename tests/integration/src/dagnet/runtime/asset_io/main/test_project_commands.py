"""Exercise project creation and provider diagnostics with the installed entry point."""

import json
import subprocess
import sys
import tomllib
from importlib.metadata import version
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


@pytest.mark.parametrize(
    "test_case", [PayloadCase("--select-file", 1)], ids=lambda case: case.description
)
def test_given_the_installed_command_tree_when_loading_help_then_shared_actions_resolve(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    command: str = str(Path(sys.executable).with_name("dgn"))
    result: subprocess.CompletedProcess[str] = subprocess.run(
        [command, "build", "--help"], cwd=tmp_path, capture_output=True, text=True, check=True
    )
    assert result.stdout.count(test_case.description) >= test_case.expected_size
    assert "--vars" in result.stdout
    assert result.stderr == ""


@pytest.mark.parametrize(
    "test_case", [PayloadCase("python", 1), PayloadCase("python/nodes", 1)], ids=lambda case: case.description
)
def test_given_a_linked_node_directory_when_initializing_then_no_files_escape(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    root: Path = tmp_path / "project"
    outside: Path = tmp_path / "outside"
    outside.mkdir()
    (outside / "note.txt").touch()
    link: Path = root / test_case.description
    link.parent.mkdir(parents=True)
    link.symlink_to(outside, target_is_directory=True)
    result: subprocess.CompletedProcess[bytes] = subprocess.run(
        [Path(sys.executable).with_name("dgn"), "init"], cwd=root, capture_output=True
    )
    assert result.returncode == test_case.expected_size and b"directory link" in result.stderr
    assert list(outside.iterdir()) == [outside / "note.txt"]
    assert not (root / "dagnet_project.toml").exists()


@pytest.mark.parametrize(
    "test_case", [PayloadCase("Orders-Catalog", 1)], ids=lambda case: case.description
)
def test_given_a_new_project_when_diagnosing_then_only_setting_names_are_visible(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    root: Path = tmp_path / test_case.description
    command: list[str] = [
        str(Path(sys.executable).with_name("dgn")),
        "--project-dir",
        str(root),
    ]
    assert b"uv lock" in subprocess.check_output([*command, "init"])
    config: Path = root / "dagnet_project.toml"
    assert tomllib.loads(config.read_text())["name"] == "orders_catalog"
    assert ".env" in (root / ".gitignore").read_text().splitlines()
    project: Path = root / "pyproject.toml"
    assert f"dagnet=={version('dagnet')}" in tomllib.loads(project.read_text())["project"]["dependencies"]
    lock: Path = root / "uv.lock"
    assert not lock.exists()
    lock.write_text("version = 1\n")
    for file, remedy in ((lock, "uv lock"), (project, "uv init --bare")):
        saved: Path = file.rename(root / "saved.toml")
        for flags in (["plan", "--json"], ["build", "--json"], ["dev", "--port", "0"]):
            missing: subprocess.CompletedProcess[str] = subprocess.run(
                [command[0], *flags], cwd=root, capture_output=True, text=True, timeout=20
            )
            output: str = missing.stdout + missing.stderr
            assert missing.returncode != 0 and "Traceback" not in output, output
            assert file.name in output and remedy in " ".join(output.split()), output
            assert flags[0] == "dev" or not missing.stdout
        saved.rename(file)
    (root / "python/nodes/orders.py").unlink()
    empty_dev: subprocess.CompletedProcess[str] = subprocess.run(
        [command[0], "dev", "--port", "0"], cwd=root, capture_output=True, text=True, timeout=20
    )
    assert empty_dev.returncode != 0 and "@asset" in empty_dev.stderr + empty_dev.stdout
    for verb, empty in (("plan", []), ("build", {})):
        empty_run: subprocess.CompletedProcess[str] = subprocess.run(
            [*command, verb, "--json"], capture_output=True, text=True, check=True
        )
        assert json.loads(empty_run.stdout)["assets"] == empty
    assert subprocess.run([*command, "build", "--select", "missing"], check=False).returncode != 0
    (root / "python/nodes/orders.py").write_text(
        "from dagnet.assets import asset\n@asset()\ndef orders(ctx): return 1\n"
    )
    subprocess.run([*command, "build"], check=True)
    original: str = config.read_text() + "\n# retained\n"
    config.write_text(original)
    assert subprocess.run([*command, "init"]).returncode == 1
    assert config.read_text() == original
    (root / "python/providers/catalog.py").write_text("""
from dagnet.providers import Provider
from pydantic import Field
class Catalog(Provider):
    model_config = {"env_prefix": "CATALOG_"}
    size: int
    key: str = Field(validation_alias="ORDERS_ACCESS")
    def setup(self, ctx): raise AssertionError("debug must not set up services")
""")
    env: Path = root / ".env"
    env.write_text("ORDERS_ACCESS=sample-value\n")
    debug: list[str] = [*command, "debug", "--verbose", "--json"]
    result: subprocess.CompletedProcess[str] = subprocess.run(
        debug, capture_output=True, text=True, check=True
    )
    assert "sample-value" not in result.stdout + result.stderr
    data: dict = json.loads(result.stdout)
    assert data["missing_secrets"] == test_case.expected_size
    assert {row["message"]: row["status_message"] for row in data["providers"][1:]} == {
        "CATALOG_SIZE": "missing",
        "ORDERS_ACCESS": "set from env file",
    }
    env.write_text("CATALOG_SIZE=invalid-value\n")
    result = subprocess.run(debug, capture_output=True, text=True)
    assert result.returncode == 1
    assert "invalid-value" not in result.stdout + result.stderr
