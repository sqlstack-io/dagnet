"""The checkout determines the name and bytes, never the location process."""

import hashlib
import subprocess
import tarfile
from pathlib import Path

import pytest
import zstandard

from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.main.pack_bundle import pack_bundle
from dagnet.snapshots.main.read_checkout import read_checkout
from dagnet.snapshots.models import Bundle, Checkout
from tests.integration.src.dagnet.runtime.snapshots.main._test_types import (
    CheckoutCase,
    IgnoreCase,
)


@pytest.mark.parametrize(
    "test_case",
    [
        CheckoutCase("implicit live", "default", None, "--snapshot default"),
        CheckoutCase("normalized live", "Default", None, "--snapshot default"),
        CheckoutCase("typed", "main", "review-X", "--snapshot review_x"),
    ],
    ids=lambda case: case.description,
)
def test_given_an_unsafe_name_when_publishing_then_require_an_explicit_choice(
    tmp_path: Path, test_case: CheckoutCase
) -> None:
    subprocess.run(["git", "init", "-b", test_case.branch], cwd=tmp_path, check=True)
    with pytest.raises(SnapshotError, match=test_case.expected_value):
        read_checkout(root=tmp_path, typed=test_case.typed)


@pytest.mark.parametrize(
    "test_case",
    [
        CheckoutCase("branch", "orders/fix-X", None, "orders_fix_x"),
        CheckoutCase("explicit live", "main", "default", "default"),
    ],
    ids=lambda case: case.description,
)
def test_given_a_dirty_checkout_when_packaged_then_hash_only_published_files(
    tmp_path: Path, test_case: CheckoutCase
) -> None:
    root: Path = tmp_path / "project"
    root.mkdir()
    (root / "python/nodes").mkdir(parents=True)
    for name in (
        "dagnet_project.toml",
        "pyproject.toml",
        "python/nodes/orders.py",
        "uv.lock",
    ):
        (root / name).write_bytes(b"# source\n")
    (root / "dagnet_project.toml").write_text(
        'env_file = "settings"\n[targets.dev]\nenv_file = "orders.env"\n'
    )
    (root / "dagnet_local.toml").write_text('env_file = "local.settings"\n')
    for private in ("settings", "orders.env", "local.settings", ".env"):
        (root / private).write_text("ORDER_COUNT=17\n")
    (root / ".gitignore").write_text("*.log\n")
    (root / "orders").write_text("old")
    (root / "before.sql").write_text("select 1")
    subprocess.run(["git", "init", "-b", test_case.branch], cwd=tmp_path, check=True)
    subprocess.run(["git", "add", "."], cwd=root, check=True)
    subprocess.run(
        [
            "git",
            "-c",
            "user.name=Example",
            "-c",
            "user.email=dev@example.com",
            "commit",
            "-m",
            "initial",
        ],
        cwd=root,
        check=True,
    )
    (root / "python/nodes/orders.py").write_bytes(b"# changed\n")
    (root / "ignored.log").write_bytes(b"ignore")
    (root / ".dagnet").mkdir()
    (root / ".dagnet/runtime").touch()
    (root / "orders.env").unlink()
    (root / "local.settings").write_text("ORDER_COUNT=42\n")
    checkout: Checkout = read_checkout(root=root, typed=test_case.typed)
    assert checkout.name == test_case.expected_value
    assert checkout.branch == test_case.branch
    assert checkout.commit and checkout.changed_files == ("python/nodes/orders.py",)
    (root / "orders").unlink()
    (root / "orders").mkdir()
    (root / "orders/model.py").write_bytes(b"# replacement\n")
    subprocess.run(["git", "mv", "before.sql", "after.sql"], cwd=root, check=True)
    assert set(read_checkout(root=root, typed=test_case.typed).changed_files) == {
        "after.sql",
        "before.sql",
        "orders",
        "orders/model.py",
        "python/nodes/orders.py",
    }
    output: Path = tmp_path / "code.tar.zst"
    bundle: Bundle = pack_bundle(root=root, output=output)
    assert bundle.code_hash == hashlib.sha256(output.read_bytes()).hexdigest()
    assert bundle.env_hash == hashlib.sha256(b"# source\n").hexdigest()
    with (
        output.open("rb") as stream,
        zstandard.ZstdDecompressor().stream_reader(stream) as reader,
        tarfile.open(fileobj=reader, mode="r|") as archive,
    ):
        assert archive.getnames() == [
            ".gitignore",
            "after.sql",
            "dagnet_project.toml",
            "orders/model.py",
            "pyproject.toml",
            "python/nodes/orders.py",
            "uv.lock",
        ]
    (root / "ignored.log").write_bytes(b"different")
    (root / "python/nodes/orders.py").touch()
    assert pack_bundle(root=root, output=tmp_path / "second") == bundle
    (root / "python/nodes/orders.py").write_bytes(b"# other\n")
    assert (
        pack_bundle(root=root, output=tmp_path / "third").code_hash != bundle.code_hash
    )

    (root / "after.sql").unlink()
    assert set(read_checkout(root=root, typed=test_case.typed).changed_files) == {
        "before.sql",
        "orders",
        "orders/model.py",
        "python/nodes/orders.py",
    }
    (root / "orders/model.py").unlink()
    (root / "orders").rmdir()
    (tmp_path / "model.py").write_bytes(b"outside")
    with pytest.MonkeyPatch.context() as patch:
        selected: list[Path] = [
            Path(name)
            for name in (
                "dagnet_project.toml",
                "orders/model.py",
                "python/nodes/orders.py",
                "pyproject.toml",
                "uv.lock",
            )
        ]
        patch.setattr(
            "dagnet.snapshots.main.pack_bundle.project_files", lambda **kwargs: selected
        )
        (root / "orders").symlink_to(tmp_path, target_is_directory=True)
        with pytest.raises(SnapshotError, match="orders"):
            pack_bundle(root=root, output=tmp_path / "fourth")


@pytest.mark.parametrize(
    "test_case",
    [
        IgnoreCase("leading space", " !orders.log", []),
        IgnoreCase("leading tab", "\t!orders.log", []),
        IgnoreCase("negation", "!orders.log", ["orders.log"]),
    ],
    ids=lambda case: case.description,
)
def test_given_no_git_repository_when_packaging_then_only_an_initial_bang_negates(
    tmp_path: Path, test_case: IgnoreCase
) -> None:
    root: Path = tmp_path / "project"
    root.mkdir()
    (root / "python/nodes").mkdir(parents=True)
    for name in (
        "dagnet_project.toml",
        "pyproject.toml",
        "python/nodes/orders.py",
        "uv.lock",
        "orders.log",
    ):
        (root / name).write_text("# example")
    (root / ".gitignore").write_text(f"*.log\n{test_case.pattern}\n")
    output: Path = tmp_path / "code.tar.zst"
    pack_bundle(root=root, output=output)
    with (
        output.open("rb") as stream,
        zstandard.ZstdDecompressor().stream_reader(stream) as reader,
        tarfile.open(fileobj=reader, mode="r|") as archive,
    ):
        assert archive.getnames() == [
            ".gitignore",
            "dagnet_project.toml",
            *test_case.expected_files,
            "pyproject.toml",
            "python/nodes/orders.py",
            "uv.lock",
        ]
