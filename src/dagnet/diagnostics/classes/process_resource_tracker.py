"""Sample process CPU and peak memory for diagnostics."""

import os
import sys
import time

from dagnet.diagnostics.constants import DARWIN, LINUX
from dagnet.diagnostics.models import ProcessResourceUsage


class ProcessResourceTracker:
    def __init__(self) -> None:
        self._start = time.monotonic()
        self._cpu = os.times()

    def finish(self) -> ProcessResourceUsage:
        cpu: os.times_result = os.times()
        rss: int | None = None
        if sys.platform in {LINUX, DARWIN}:
            import resource

            rss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
            if sys.platform == LINUX:
                rss *= 1024
        return ProcessResourceUsage(
            time.monotonic() - self._start,
            cpu.user - self._cpu.user,
            cpu.system - self._cpu.system,
            rss,
        )
