"""The clutter guard tells product vocabulary, such as error codes and run logs, from process notes."""

import subprocess
from pathlib import Path

import pytest

from scripts.clutter_guard._helpers.content import declared_error_codes, text_findings
from scripts.clutter_guard._helpers.paths import path_findings
from scripts.clutter_guard.constants import DECISION_REFERENCE, PROCESS_NOTE_FILE
from scripts.clutter_guard.main.check import run_clutter_guard
from scripts.clutter_guard.models import Finding
from tests.unit.scripts.clutter_guard._test_types import (
    DeclaredCodesTestCase,
    GuardRunTestCase,
    PathFindingsTestCase,
    TextFindingsTestCase,
)

# Spelled in parts so the guard does not match this file's own source.
MISSING_SECRET: str = "D" + "012"
IMPORT_FAILURE: str = "D" + "011"
DECLARATION: str = f'pub(crate) const MISSING_SECRET_ERROR_CODE: &str = "{MISSING_SECRET}";\n'


@pytest.mark.parametrize(
    "test_case",
    [
        TextFindingsTestCase(
            "a declared error code is product text",
            f"Nodes using the provider fail with `{MISSING_SECRET}` before connecting.",
            frozenset({MISSING_SECRET}),
            [],
        ),
        TextFindingsTestCase(
            "an error code no constant declares is still a decision reference",
            f"Codes such as `error[{IMPORT_FAILURE}]` stay as they are.",
            frozenset({MISSING_SECRET}),
            [DECISION_REFERENCE],
        ),
        TextFindingsTestCase(
            "a decision reference stays banned beside a declared code",
            f"// a job's own plan, frozen as its launch is ({'D' + '3117'})",
            frozenset({MISSING_SECRET}),
            [DECISION_REFERENCE],
        ),
        TextFindingsTestCase(
            "a log line's batch number is product text",
            "scoring " + "batch 3\nbatch 40 done",
            frozenset(),
            [],
        ),
        TextFindingsTestCase(
            "a numbered batch of work is a decision reference",
            "B" + "atch 3 moved the readers.",
            frozenset(),
            [DECISION_REFERENCE],
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_text_when_checking_content_then_only_process_references_are_findings(
    test_case: TextFindingsTestCase,
) -> None:
    findings: list[Finding] = text_findings(
        path="docs/projects.md", text=test_case.text, error_codes=test_case.error_codes
    )

    assert [finding.clutter_class for finding in findings] == test_case.expected_classes


@pytest.mark.parametrize(
    "test_case",
    [
        DeclaredCodesTestCase(
            "a code constant declares its code",
            DECLARATION,
            frozenset({MISSING_SECRET}),
        ),
        DeclaredCodesTestCase(
            "a constant not named as a code declares nothing",
            f'const MISSING_SECRET: &str = "{MISSING_SECRET}";\n',
            frozenset(),
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_rust_source_when_reading_error_codes_then_only_code_constants_count(
    test_case: DeclaredCodesTestCase,
) -> None:
    assert declared_error_codes(test_case.text) == test_case.expected_codes


@pytest.mark.parametrize(
    "test_case",
    [
        PathFindingsTestCase("a run-log folder of code", "ui/src/lib/shared/run-log/log.ts", []),
        PathFindingsTestCase("a run-log code file", "ui/e2e/run-log-follow.spec.ts", []),
        PathFindingsTestCase("a run-log note", "docs/run-log.md", [PROCESS_NOTE_FILE]),
        PathFindingsTestCase(
            "a run-log folder of notes", "docs/run-logs/today.md", [PROCESS_NOTE_FILE]
        ),
        PathFindingsTestCase("a worklist code file", "ui/src/worklist.ts", [PROCESS_NOTE_FILE]),
    ],
    ids=lambda case: case.description,
)
def test_given_a_path_when_checking_it_then_only_process_notes_are_findings(
    test_case: PathFindingsTestCase,
) -> None:
    assert [finding.clutter_class for finding in path_findings(path=test_case.path)] == (
        test_case.expected_classes
    )


@pytest.mark.parametrize(
    "test_case",
    [
        GuardRunTestCase(
            "a code the product declares may be cited anywhere",
            {
                "crates/runs/src/constants.rs": DECLARATION,
                "docs/projects.md": f"Runs fail with `{MISSING_SECRET}`.\n",
            },
            0,
        ),
        GuardRunTestCase(
            "a code the product does not declare is refused",
            {"docs/projects.md": f"Runs fail with `{MISSING_SECRET}`.\n"},
            1,
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_a_repository_when_running_the_guard_then_it_reads_the_declared_codes(
    test_case: GuardRunTestCase, tmp_path: Path
) -> None:
    _ = subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    for path, text in test_case.files.items():
        (tmp_path / path).parent.mkdir(parents=True, exist_ok=True)
        _ = (tmp_path / path).write_text(text)
    _ = subprocess.run(["git", "-C", str(tmp_path), "add", "."], check=True)

    assert run_clutter_guard(["--root", str(tmp_path)]) == test_case.expected_exit
