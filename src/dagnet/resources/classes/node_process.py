"""Start one interpreter behind a gate, before it can import the project."""

import os
import socket
import subprocess
import sys
from contextlib import ExitStack, suppress
from pathlib import Path
from typing import BinaryIO, cast

import psutil

from dagnet.resources._helpers.limits import bind_group, close_group
from dagnet.resources._helpers.mps import shared_devices
from dagnet.resources._helpers import subreaper
from dagnet.resources.constants import CLAIM_FD, CREATE_SUSPENDED, WORKER_CLAIM
from dagnet.resources.exceptions import InventoryError, MemoryLimitExceeded

if psutil.WINDOWS:
    from dagnet._native import NodeJob


class NodeProcess:
    @staticmethod
    def check_gpu(gpu: float) -> None:
        if not gpu.is_integer() and shared_devices() != {
            os.environ["CUDA_VISIBLE_DEVICES"]
        }:
            raise InventoryError(
                "The assigned GPU is no longer shared through NVIDIA MPS"
            )

    def __init__(
        self, *, cpu: int, memory: int, env: dict[str, str] | None = None
    ) -> None:
        self.cpu = cpu
        self.memory = memory
        self.env = dict(env or {})
        if cpu:
            for name in ("OMP_NUM_THREADS", "POLARS_MAX_THREADS"):
                if self.env.setdefault(name, str(cpu)) != str(cpu):
                    raise InventoryError(
                        f"Conflicting device environment variable: {name}"
                    )

    def _watch(self, *, root: psutil.Process, descendants: set[psutil.Process]) -> None:
        used: int = 0
        for process in (root, *descendants):
            with suppress(psutil.NoSuchProcess):
                if process.is_running():
                    used += process.memory_info().rss
        if used > self.memory:
            raise MemoryLimitExceeded(used_bytes=used, leased_bytes=self.memory)

    def _bind_linux(self, root: psutil.Process) -> Path | None:
        if self.cpu:
            root.cpu_affinity(root.cpu_affinity()[: self.cpu])
        with suppress(OSError):
            Path(f"/proc/{root.pid}/oom_score_adj").write_text("1000")
        return bind_group(pid=root.pid, cpu=self.cpu, memory=self.memory)

    def run(self, *, command: list[str], request: bytes, output: BinaryIO) -> int:
        """On Unix a guardian holds the claim lock through child cleanup on worker EOF."""
        env: dict[str, str] = dict(os.environ) | self.env
        with ExitStack() as stack:
            leader: subprocess.Popen[bytes] | None = None
            argv: list[str] = [sys.executable, "-I", "-B", *command]
            handles: tuple[int, ...] = (CLAIM_FD,) if WORKER_CLAIM in env else ()
            control: socket.socket | None = None
            if psutil.LINUX:
                control, channel = socket.socketpair(type=socket.SOCK_SEQPACKET)
                stack.enter_context(control)
                stack.enter_context(channel)
                handles += (channel.fileno(),)
                argv = [
                    sys.executable,
                    "-I",
                    "-S",
                    subreaper.__file__,
                    str(channel.fileno()),
                    *argv,
                ]
            elif psutil.POSIX:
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
                        pass_fds=handles,
                    )
                )
            child: subprocess.Popen[bytes] = stack.enter_context(
                subprocess.Popen(
                    argv,
                    pass_fds=handles if psutil.LINUX else (),
                    stdin=subprocess.PIPE,
                    stdout=output,
                    env=env,
                    process_group=leader.pid
                    if leader
                    else (0 if psutil.LINUX else None),
                    creationflags=CREATE_SUSPENDED if psutil.WINDOWS else 0,
                )
            )
            descendants: set[psutil.Process] = set()
            group: Path | None = None
            job: NodeJob | None = None
            try:
                root: psutil.Process = psutil.Process(child.pid)
                tree: psutil.Process = root
                if control is not None:
                    channel.close()
                    root = psutil.Process(int(control.recv(32)))
                if psutil.WINDOWS:
                    affinity: int = sum(1 << i for i in root.cpu_affinity()[: self.cpu])
                    job = NodeJob(child.pid, affinity, self.memory)
                if psutil.LINUX:
                    group = self._bind_linux(root)
                with cast(BinaryIO, child.stdin) as pipe:
                    pipe.write(request)
                if job is not None:
                    while True:
                        code: int | None = child.poll()
                        peak: int | None = job.memory_failure()
                        if peak is not None:
                            raise MemoryLimitExceeded(
                                used_bytes=peak, leased_bytes=self.memory
                            )
                        if code is not None:
                            return code
                        with suppress(subprocess.TimeoutExpired):
                            child.wait(timeout=1)
                while child.poll() is None:
                    with suppress(psutil.NoSuchProcess):
                        descendants.update(tree.children(recursive=True))
                        descendants.discard(root)
                    if self.memory and group is None:
                        self._watch(root=root, descendants=descendants)
                    with suppress(subprocess.TimeoutExpired):
                        child.wait(timeout=1)
                return child.returncode
            finally:
                if job is not None:
                    job.stop()
                if control is not None:
                    control.close()
                    child.wait()
                if leader is not None:
                    cast(BinaryIO, leader.stdin).close()
                    leader.wait()
                child.kill()
                for process in descendants:
                    with suppress(psutil.NoSuchProcess):
                        process.kill()
                        process.wait()
                child.wait()
                if group is not None:
                    close_group(group=group, memory=self.memory)
