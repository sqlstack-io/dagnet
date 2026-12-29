"""Start one interpreter behind a gate, before it can import the project."""

import os
import subprocess
import sys
from contextlib import suppress
from pathlib import Path
from typing import BinaryIO, cast

import psutil

from dagnet.resources._helpers.limits import bind_group, close_group
from dagnet.resources.exceptions import MemoryLimitExceeded


class NodeProcess:
    def __init__(self, *, cpu: int, memory: int) -> None:
        self.cpu = cpu
        self.memory = memory

    def run(self, *, command: list[str], request: bytes, output: BinaryIO) -> int:
        env: dict[str, str] = dict(os.environ)
        if self.cpu:
            env["OMP_NUM_THREADS"] = env["POLARS_MAX_THREADS"] = str(self.cpu)
        with subprocess.Popen(
            [sys.executable, "-I", "-B", *command],
            stdin=subprocess.PIPE,
            stdout=output,
            env=env,
        ) as child:
            descendants: set[psutil.Process] = set()
            group: Path | None = None
            try:
                root: psutil.Process = psutil.Process(child.pid)
                if psutil.LINUX:
                    if self.cpu:
                        root.cpu_affinity(root.cpu_affinity()[: self.cpu])
                    with suppress(OSError):
                        Path(f"/proc/{child.pid}/oom_score_adj").write_text("1000")
                    group = bind_group(pid=child.pid, cpu=self.cpu, memory=self.memory)
                with cast(BinaryIO, child.stdin) as pipe:
                    pipe.write(request)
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
                child.kill()
                for process in descendants:
                    with suppress(psutil.NoSuchProcess):
                        process.kill()
                child.wait()
                if group is not None:
                    close_group(group=group, memory=self.memory)
