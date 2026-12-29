"""Downloaded files reach the shared snapshot cache only after verification."""

import hashlib
import subprocess
import tarfile
from dataclasses import replace
from pathlib import Path
from uuid import UUID, uuid4

import pytest
import zstandard

from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.main.install_bundle import install_bundle
from dagnet.snapshots.main.pack_bundle import pack_bundle
from dagnet.snapshots.main.read_checkout import read_checkout
from dagnet.snapshots.models import Bundle, ProjectLayout
from tests.integration.src.dagnet.runtime.snapshots.main._test_types import (
    BundleCase,
    IgnoreCase,
)


@pytest.mark.parametrize(
    "test_case",
    [
        IgnoreCase(
            "custom layout",
            "ignored.txt",
            [".gitignore", "orders.sql", "orders.toml", "pyproject.toml", "uv.lock"],
        )
    ],
    ids=lambda case: case.description,
)
def test_given_host_layout_when_installed_then_only_project_sources_arrive(
    tmp_path: Path, test_case: IgnoreCase
) -> None:

    layout: ProjectLayout = ProjectLayout(
        "orders.toml", "local.toml", frozenset({".state"})
    )
    root: Path = tmp_path / "orders"
    root.mkdir()
    (root / layout.project).write_text('[targets.dev]\nenv_file = "orders.env"')
    (root / layout.local).write_text('env_file = "local.env"')
    (root / ".gitignore").write_text(test_case.pattern)
    for name in ("orders.env", "local.env", ".state", "ignored.txt", ".env"):
        (root / name).write_text("private")
    for name in ("pyproject.toml", "uv.lock", "orders.sql"):
        (root / name).write_text(name)
    archive: Path = tmp_path / "bundle"
    bundle: Bundle = pack_bundle(root=root, output=archive, layout=layout)
    project: Path = install_bundle(
        source=archive,
        expected=bundle,
        store=tmp_path / "copies",
        location=uuid4(),
        snapshot=uuid4(),
        layout=layout,
    )
    assert sorted(p.name for p in project.iterdir()) == test_case.expected_files
    subprocess.run(["git", "init", "-q"], cwd=root, check=True)
    assert pack_bundle(root=root, output=tmp_path / "second", layout=layout) == bundle
    assert sorted(read_checkout(root=root, typed="default", layout=layout).changed_files) == test_case.expected_files


@pytest.mark.parametrize(
    "test_case",
    [BundleCase("changed source", "changed", "does not match")],
    ids=lambda case: case.description,
)
def test_given_two_generations_when_installed_then_share_only_unchanged_files(
    tmp_path: Path,
    test_case: BundleCase,
) -> None:
    root: Path = tmp_path / "project"
    root.mkdir()
    (root / "dagnet_project.toml").write_text('name = "orders"')
    for name in ("pyproject.toml", "project.py", "uv.lock"):
        (root / name).write_text(name)
    store: Path = tmp_path / "copies"
    location: UUID = uuid4()
    first: Path = tmp_path / "first"
    bundle: Bundle = pack_bundle(root=root, output=first)
    for field in ("code_hash", "env_hash"):
        with pytest.raises(SnapshotError, match=test_case.expected_error):
            install_bundle(
                source=first,
                expected=replace(bundle, **{field: "0" * 64}),
                store=store,
                location=location,
                snapshot=uuid4(),
            )
        assert not store.exists()
    old: Path = install_bundle(
        source=first, expected=bundle, store=store, location=location, snapshot=uuid4()
    )
    (root / "project.py").write_text(test_case.value)
    second: Path = tmp_path / "second"
    new: Path = install_bundle(
        source=second,
        expected=pack_bundle(root=root, output=second),
        store=store,
        location=location,
        snapshot=uuid4(),
    )
    assert (old / "project.py").read_text() == "project.py"
    assert (new / "project.py").read_text() == test_case.value
    assert (old / "uv.lock").samefile(new / "uv.lock")


@pytest.mark.parametrize(
    "test_case",
    [
        BundleCase("outside link", "../other", "Unsafe bundle member"),
        BundleCase("internal link", "other", "Unsafe bundle member"),
    ],
    ids=lambda case: case.description,
)
def test_given_a_link_when_installing_then_reject_the_archive(
    tmp_path: Path, test_case: BundleCase
) -> None:
    source: Path = tmp_path / "archive"
    with (
        source.open("xb") as stream,
        zstandard.ZstdCompressor().stream_writer(stream) as writer,
        tarfile.open(mode="w|", fileobj=writer) as archive,
    ):
        link: tarfile.TarInfo = tarfile.TarInfo("project.py")
        link.type = tarfile.SYMTYPE
        link.linkname = test_case.value
        archive.addfile(link)
    expected: Bundle = Bundle(
        hashlib.sha256(source.read_bytes()).hexdigest(), "", source.stat().st_size
    )
    with pytest.raises(SnapshotError, match=test_case.expected_error):
        install_bundle(
            source=source,
            expected=expected,
            store=tmp_path / "copies",
            location=uuid4(),
            snapshot=uuid4(),
        )
