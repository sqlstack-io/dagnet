"""Select checkout files without following links or including run process state."""

import subprocess
import tomllib
from collections.abc import Iterator
from pathlib import Path

from pathspec import GitIgnoreSpec
from pathspec.util import CheckResult

from dagnet.snapshots.constants import EXCLUDED
from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.main._open_source import open_source
from dagnet.snapshots.models import ProjectLayout


def project_files(
    *, root: Path, layout: ProjectLayout, deletions: set[Path] | None = None
) -> list[Path]:
    """Select archive members, optionally including deleted sources for approval."""
    excluded: frozenset[str] = EXCLUDED | layout.private | {layout.local}
    if any((path / ".git").exists() for path in (root, *root.parents)):
        result: subprocess.CompletedProcess = subprocess.run(
            [
                "git",
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
                "--",
                ".",
            ],
            cwd=root,
            capture_output=True,
            check=False,
        )
        if result.returncode:
            raise SnapshotError(
                f"Could not list checkout: {result.stderr.decode().strip()}"
            )
        paths: set[Path] = {
            Path(name.decode()) for name in result.stdout.split(b"\0") if name
        }
    else:
        paths = set(_walk(root=root, rules=[], excluded=excluded))
    if deletions:
        paths |= deletions
    files: list[Path] = []
    for relative in sorted(paths, key=Path.as_posix):
        if excluded.intersection(relative.parts):
            continue
        if deletions and relative in deletions:
            files.append(relative)
            continue
        path: Path = root / relative
        if path.resolve() != path or path.is_symlink():
            raise SnapshotError(f"Snapshot files must not be links: {relative}")
        if path.is_file():
            files.append(relative)
        elif path.is_dir() and not (path / ".git").exists():
            continue
        elif path.exists():
            raise SnapshotError(f"Expected a regular file: {relative}")
    private: set[Path] = _environment_files(root=root, layout=layout)
    return [path for path in files if root / path not in private]


def _environment_files(*, root: Path, layout: ProjectLayout) -> set[Path]:
    private: set[Path] = set()
    for name in (layout.project, layout.local):
        if not (root / name).exists():
            continue
        with open_source(root=root, path=Path(name)) as reader:
            config: dict = tomllib.load(reader)
        for layer in (config, *config.get("targets", {}).values()):
            if value := layer.get("env_file"):
                private.add((root / value).resolve())
    return private


def _walk(
    *, root: Path, rules: list[tuple[Path, GitIgnoreSpec]], excluded: frozenset[str]
) -> Iterator[Path]:
    ignore: Path = root / ".gitignore"
    if ignore.is_file() and not ignore.is_symlink():
        patterns: GitIgnoreSpec = GitIgnoreSpec.from_lines(
            "\\" + line if line[:1].isspace() and line.strip() else line
            for line in ignore.read_text().splitlines()
        )
        rules = [*rules, (root, patterns)]
    for path in root.iterdir():
        if path.name in excluded:
            continue
        directory: bool = path.is_dir() and not path.is_symlink()
        for base, rule in reversed(rules):
            match: CheckResult | None = rule.check_file(
                path.relative_to(base).as_posix() + ("/" if directory else "")
            )
            if match.include is not None:
                break
        else:
            match = None
        if match and match.include:
            continue
        if directory:
            for child in _walk(root=path, rules=rules, excluded=excluded):
                yield Path(path.name) / child
        else:
            yield Path(path.name)
