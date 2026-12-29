"""Start one interpreter behind a gate, before it can import the project."""

import os
import subprocess
import sys
from contextlib import ExitStack, suppress
from pathlib import Path
from typing import BinaryIO, cast

import psutil

from dagnet.resources._helpers.limits import bind_group, close_group
from dagnet.resources.constants import CLAIM_FD, CREATE_SUSPENDED, WORKER_CLAIM
from dagnet.resources.exceptions import MemoryLimitExceeded

if psutil.WINDOWS:
    from dagnet._native import NodeJob


class NodeProcess:
    def __init__(self, *, cpu: int, memory: int) -> None:
        self.cpu = cpu
        self.memory = memory

    def run(self, *, command: list[str], request: bytes, output: BinaryIO) -> int:
        """On Unix a group leader holds the claim lock and kills the whole group on worker EOF."""
        env: dict[str, str] = dict(os.environ)
        if self.cpu:
            env["OMP_NUM_THREADS"] = env["POLARS_MAX_THREADS"] = str(self.cpu)
        with ExitStack() as stack:
            leader: subprocess.Popen[bytes] | None = None
            if psutil.POSIX:
                leader = stack.enter_context(
                    subprocess.Popen(
                        [
                            sys.executable,
                            "-I",
                            "-S",
                            "-c",
                            "import os,signal; os.read(0,1); os.killpg(0,signal.SIGKILL)",
                        ],
                        stdin=subprocess.PIPE,
                        process_group=0,
                        pass_fds=(CLAIM_FD,) if WORKER_CLAIM in env else (),
                    )
                )
            child: subprocess.Popen[bytes] = stack.enter_context(
                subprocess.Popen(
                    [sys.executable, "-I", "-B", *command],
                    stdin=subprocess.PIPE,
                    stdout=output,
                    env=env,
                    process_group=leader.pid if leader else None,
                    creationflags=CREATE_SUSPENDED if psutil.WINDOWS else 0,
                )
            )
            descendants: set[psutil.Process] = set()
            group: Path | None = None
            job: NodeJob | None = None
            try:
                root: psutil.Process = psutil.Process(child.pid)
                if psutil.WINDOWS:
                    affinity: int = sum(1 << i for i in root.cpu_affinity()[: self.cpu])
                    job = NodeJob(child.pid, affinity, self.memory)
                if psutil.LINUX:
                    if self.cpu:
                        root.cpu_affinity(root.cpu_affinity()[: self.cpu])
                    with suppress(OSError):
                        Path(f"/proc/{child.pid}/oom_score_adj").write_text("1000")
                    group = bind_group(pid=child.pid, cpu=self.cpu, memory=self.memory)
                with cast(BinaryIO, child.stdin) as pipe:
                    pipe.write(request)
                if job is not None:
                    while True:
                        code: int | None = child.poll()
                        peak: int | None = job.memory_failure()
                        if peak is not None:
                            raise MemoryLimitExceeded(used_bytes=peak, leased_bytes=self.memory)
                        if code is not None:
                            return code
                        with suppress(subprocess.TimeoutExpired):
                            child.wait(timeout=1)
                while child.poll() is None:
                    with suppress(psutil.NoSuchProcess):
                        descendants.update(root.children(recursive=True))
                    if self.memory and group is None:
                        used: int = 0
                        for process in (root, *descendants):
                            with suppress(psutil.NoSuchProcess):
                                if process.is_running():
                                    used += process.memory_info().rss
                        if used > self.memory:
                            raise MemoryLimitExceeded(
                                used_bytes=used, leased_bytes=self.memory
                            )
                    with suppress(subprocess.TimeoutExpired):
                        child.wait(timeout=1)
                return child.returncode
            finally:
                if job is not None:
                    job.stop()
                if leader is not None:
                    cast(BinaryIO, leader.stdin).close()
                    leader.wait()
                child.kill()
                for process in descendants:
                    with suppress(psutil.NoSuchProcess):
                        process.kill()
                child.wait()
                if group is not None:
                    close_group(group=group, memory=self.memory)
