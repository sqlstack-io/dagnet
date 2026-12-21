"""Exercise the installed CLI and native selector parser."""

import json
import subprocess

import pytest

from tests.integration.src.dagnet.runtime.resources.main._test_types import OverrideCase


@pytest.mark.parametrize(
    "test_case",
    [
        OverrideCase("whole request", ("--resources", "gpu=1,memory=32Gi"), "1Gi"),
        OverrideCase(
            "separate requests",
            ("--resources", "gpu=1", "--resources", "memory=32Gi"),
            "32Gi",
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_mixed_assets_when_overriding_then_each_value_applies_as_a_unit(
    project: list[str], test_case: OverrideCase
) -> None:
    plan: dict = json.loads(subprocess.check_output([*project, *test_case.options]))[
        "resources"
    ]
    assert plan["orders"]["after"]["memory"] == test_case.expected_value
    assert plan["orders"]["before"]["memory"] == "1Gi"
    assert "gpu" in next(iter(plan["orders"]["skipped"].values()))
    assert plan["summary"]["after"]["memory"] == "32Gi"
    assert plan["summary"]["after"]["gpu"] == 1
    assert not plan["inventory"]["applied"] and plan["inventory"]["skipped"]


@pytest.mark.parametrize(
    "test_case",
    [
        OverrideCase("job first", (), "2Gi"),
        OverrideCase("without job", ("--no-job-settings",), "1Gi"),
    ],
    ids=lambda case: case.description,
)
def test_given_a_job_when_overriding_then_scopes_cannot_expand_the_selection(
    project: list[str], test_case: OverrideCase
) -> None:
    result: dict = json.loads(
        subprocess.check_output(
            [
                *project,
                "job:orders",
                *test_case.options,
                "--resources",
                "large@tag:batch",
                "--resources",
                "memory=4Gi,gpu_memory=16Gi@summary",
            ]
        )
    )
    result = result["resources"]
    assert set(result) == {"orders", "summary"}
    assert result["orders"]["after"]["memory"] == test_case.expected_value
    assert result["summary"]["after"] == {
        "cpu": 3,
        "memory": "4Gi",
        "gpu": 1,
        "gpu_memory": "16Gi",
        "selector": {"gpu.model": ["A100"]},
        "extra": {},
    }


@pytest.mark.parametrize(
    "test_case",
    [
        OverrideCase("device mismatch", ("large@tag:prep",), "applied to no"),
        OverrideCase(
            "outside selection", ("cpu=1@inventory",), "Unknown resource scope"
        ),
        OverrideCase("unknown profile", ("typo",), "Unknown resource profile"),
        OverrideCase("unsupported unit", ("memory=2GB",), "memory"),
    ],
    ids=lambda case: case.description,
)
def test_given_an_invalid_request_when_building_then_fail_before_dispatch(
    project: list[str], test_case: OverrideCase
) -> None:
    project[1] = "build"
    result: subprocess.CompletedProcess = subprocess.run(
        [
            *project,
            "+summary",
            "--resources",
            *test_case.options,
        ],
        text=True,
        capture_output=True,
    )
    assert result.returncode == 1 and not result.stdout
    assert (
        test_case.expected_value in result.stderr
        and "asset executed" not in result.stderr
    )
