"""One Linux subreaper per node. Keep the worker's claim open until all orphans exit."""

import ctypes
import os
import select
import signal
import socket
import subprocess
import sys
from contextlib import suppress
from pathlib import Path


def supervise() -> int:
    pr_set_child_subreaper: int = 36
    if ctypes.CDLL(None, use_errno=True).prctl(pr_set_child_subreaper, 1, 0, 0, 0):
        raise OSError(ctypes.get_errno(), "Cannot supervise node descendants")
    pid: int = os.getpid()
    children: Path = Path(f"/proc/{pid}/task/{pid}/children")
    with socket.socket(fileno=int(sys.argv[1])) as control:
        child: subprocess.Popen[bytes] = subprocess.Popen(sys.argv[2:])
        try:
            control.sendall(str(child.pid).encode())
            while child.poll() is None:
                if select.select([control], [], [], 0.05)[0]:
                    child.kill()
                    break
            return child.wait()
        finally:
            child.kill()
            child.wait()
            while direct := children.read_text().split():
                for process in direct:
                    with suppress(ProcessLookupError):
                        os.kill(int(process), signal.SIGKILL)
                for process in direct:
                    os.waitpid(int(process), 0)


if __name__ == "__main__":
    sys.exit(supervise())
