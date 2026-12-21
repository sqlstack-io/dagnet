import subprocess
import tomllib
from pathlib import Path

import psutil
from dagnet.resources.constants import EXCLUSIVE
from dagnet.resources.exceptions import ResourceError
from dagnet.resources.models import NvidiaSettings


def mps_shares(path: Path) -> int | None:
    if not path.exists():
        return None
    with path.open("rb") as stream:
        settings: NvidiaSettings = NvidiaSettings.model_validate(
            tomllib.load(stream).get("resources", {}).get("nvidia", {})
        )
    if settings.sharing == EXCLUSIVE:
        return None
    if not psutil.LINUX:
        raise ResourceError("GPU sharing requires Linux MPS")
    try:
        response: subprocess.CompletedProcess = subprocess.run(
            ["nvidia-cuda-mps-control"],
            input="get_server_list\n",
            text=True,
            capture_output=True,
            timeout=5,
            check=True,
        )
    except (OSError, subprocess.SubprocessError) as error:
        raise ResourceError("Cannot reach the NVIDIA MPS control daemon") from error
    if response.stderr.strip() or not all(
        pid.isdecimal() for pid in response.stdout.split()
    ):
        raise ResourceError("Unexpected NVIDIA MPS control response")
    return settings.max_shares_per_gpu
