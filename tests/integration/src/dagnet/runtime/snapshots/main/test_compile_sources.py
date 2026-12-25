"""Compile projects whose files declare many assets: each file's text is sent once, and each node names its lines."""

import json
import sys
import tracemalloc
from pathlib import Path

import pytest

from dagnet.cli.main._compile_snapshot import compile_snapshot
from tests.integration.src.dagnet.runtime.snapshots.main._test_types import (
    SourcesCase,
)

#: The whole compile of 2,000 assets peaks near 16 MB; one copy of their file per asset would add over 160 MB.
PEAK_BYTES: int = 40 * 1024 * 1024


@pytest.mark.parametrize(
    "test_case",
    [
        SourcesCase(
            "one file declaring 2,000 assets",
            files=1,
            assets_per_file=2_000,
            expected_last_lines={"path": "python/nodes/many_0.py", "line": 8000, "end_line": 8002},
        ),
        SourcesCase(
            "two files declaring one asset each",
            files=2,
            assets_per_file=1,
            expected_last_lines={"path": "python/nodes/many_1.py", "line": 4, "end_line": 6},
        ),
        SourcesCase(
            "a file ending its lines with a lone carriage return",
            files=1,
            assets_per_file=3,
            expected_last_lines={"path": "python/nodes/many_0.py", "line": 12, "end_line": 14},
            newline="\r",
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_files_declaring_assets_when_compiled_then_each_file_text_is_sent_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: SourcesCase
) -> None:
    (tmp_path / "dagnet_project.toml").write_text(
        'default_target = "local"\n\n[targets.local]\nartifact_store = "file://.dagnet/many"\n'
    )
    folder: Path = tmp_path / "python" / "nodes"
    folder.mkdir(parents=True)
    texts: dict[str, str] = {}
    for file in range(test_case.files):
        texts[f"python/nodes/many_{file}.py"] = "from dagnet.assets import asset\n\n" + "".join(
            f"\n@asset()\ndef many_{file}_{i}(ctx):\n    return {i}\n"
            for i in range(test_case.assets_per_file)
        )
        (tmp_path / f"python/nodes/many_{file}.py").write_bytes(
            texts[f"python/nodes/many_{file}.py"].replace("\n", test_case.newline).encode()
        )
    monkeypatch.chdir(tmp_path)
    # A compile runs in a fresh project interpreter; here each case must not reuse the last one's modules.
    for name in ["python", "python.nodes", *(f"python.nodes.many_{file}" for file in range(test_case.files))]:
        monkeypatch.delitem(sys.modules, name, raising=False)

    tracemalloc.start()
    try:
        document: dict = compile_snapshot(name="default", target="local")
        _, peak = tracemalloc.get_traced_memory()
    finally:
        tracemalloc.stop()

    sources: dict = document["sources"]
    last: str = f"asset:many_{test_case.files - 1}_{test_case.assets_per_file - 1}"
    assert sources["files"] == texts, test_case.description
    assert len(sources["nodes"]) == test_case.files * test_case.assets_per_file, test_case.description
    assert sources["nodes"][last] == test_case.expected_last_lines, test_case.description
    # Each file's text once, plus its name and escaping and about 100 bytes of lines per node.
    allowance: int = (test_case.files + len(sources["nodes"])) * 100
    assert len(json.dumps(sources)) < sum(map(len, texts.values())) + allowance, test_case.description
    assert peak < PEAK_BYTES, f"{test_case.description}: compile peaked at {peak} bytes"
