import os
import subprocess
import sys
from contextlib import suppress
from tempfile import TemporaryFile

import psutil
import pytest

from dagnet.resources.classes.node_process import NodeProcess
from dagnet.resources.exceptions import MemoryLimitExceeded
from tests.unit.src.dagnet.resources.classes._test_types import NodeLimitTestCase


@pytest.mark.parametrize(
    "test_case",
    [NodeLimitTestCase("one core", 1, 0, expected_threads=b"1 1")],
    ids=lambda case: case.description,
)
def test_given_cpu_lease_when_started_then_bind_before_project_import(
    test_case: NodeLimitTestCase,
) -> None:
    script: str = """
import sys
assert sys.stdin.read() == 'start'
import os
print(os.environ['OMP_NUM_THREADS'], os.environ['POLARS_MAX_THREADS'])
if sys.platform == 'linux':
    assert len(os.sched_getaffinity(0)) == 1
"""
    before: str | None = os.getenv("OMP_NUM_THREADS")
    with TemporaryFile() as output:
        assert (
            NodeProcess(cpu=test_case.cpu, memory=test_case.memory).run(
                command=["-c", script], request=b"start", output=output
            )
            == 0
        )
        output.seek(0)
        assert output.read().strip() == test_case.expected_threads
    assert os.getenv("OMP_NUM_THREADS") == before


@pytest.mark.parametrize(
    "test_case",
    [NodeLimitTestCase("memory across processes", 0, 48 << 20, expected_bytes=50331648)],
    ids=lambda case: case.description,
)
def test_given_large_descendant_when_over_budget_then_only_its_tree_stops(
    test_case: NodeLimitTestCase,
) -> None:
    script: str = """
import sys
assert sys.stdin.read() == 'start'
import subprocess
child = subprocess.Popen([sys.executable, '-c', 'import time; a=bytearray(64<<20); time.sleep(15)'])
print(child.pid, flush=True)
child.wait()
"""
    with subprocess.Popen(
        [sys.executable, "-c", "import time; time.sleep(30)"]
    ) as sibling:
        try:
            with TemporaryFile() as output:
                with pytest.raises(MemoryLimitExceeded) as caught:
                    NodeProcess(cpu=test_case.cpu, memory=test_case.memory).run(
                        command=["-c", script], request=b"start", output=output
                    )
                assert caught.value.leased_bytes == test_case.expected_bytes
                assert caught.value.used_bytes > 0
                assert psutil.WINDOWS or caught.value.used_bytes >= test_case.expected_bytes
                assert not psutil.WINDOWS or caught.value.used_bytes <= test_case.expected_bytes
                output.seek(0)
                pid: int = int(output.read())
                with suppress(psutil.NoSuchProcess):
                    psutil.Process(pid).wait(timeout=3)
                assert sibling.poll() is None
        finally:
            sibling.kill()


@pytest.mark.skipif(not psutil.LINUX, reason="Linux adopts detached descendants")
@pytest.mark.parametrize(
    "test_case",
    [NodeLimitTestCase("detached before the first watchdog sample", 1, 0)],
    ids=lambda case: case.description,
)
def test_given_detached_descendant_when_node_returns_then_reap_before_release(
    test_case: NodeLimitTestCase,
) -> None:
    script: str = """
import subprocess, sys, time
assert sys.stdin.read() == 'start'
time.sleep(.15)
child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(4)'], start_new_session=True)
print(child.pid, flush=True)
"""
    with TemporaryFile() as output:
        assert NodeProcess(cpu=test_case.cpu, memory=test_case.memory).run(
            command=["-c", script], request=b"start", output=output
        ) == 0
        output.seek(0)
        assert psutil.pid_exists(int(output.read())) == test_case.expected_alive
