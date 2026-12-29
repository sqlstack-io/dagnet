"""Container entry point. Only the short-lived artifact URL goes to the pod."""

import base64
import hashlib
import io
import os
import subprocess
import sys
import tempfile
import time
import urllib.request
import zipfile
import zlib
from pathlib import Path

try:
    with urllib.request.urlopen(os.environ.pop("WHEEL_URL"), timeout=45) as response:
        raw = response.read()
    if hashlib.sha256(raw).hexdigest() != os.environ.pop("WHEEL_DIGEST"):
        raise ValueError("artifact checksum mismatch")
    with (
        tempfile.TemporaryDirectory() as tmp,
        zipfile.ZipFile(io.BytesIO(raw)) as archive,
    ):
        (wheel,) = archive.namelist()
        if (
            Path(wheel).name != wheel
            or not wheel.startswith("dagnet-")
            or not wheel.endswith(".whl")
        ):
            raise ValueError("expected a DagNet wheel")
        print("DGN-SMOKE wheel", wheel, flush=True)
        path = archive.extract(wheel, tmp)
        subprocess.run(
            [sys.executable, "-m", "pip", "install", "--no-cache-dir", path, "uv==0.12.9"],
            check=True,
            timeout=120,
        )
        probe = zlib.decompress(base64.b64decode(os.environ.pop("PROBE")))
        subprocess.run(
            [sys.executable, "-I", "-"], input=probe, check=True, timeout=100
        )
    print("DGN-SMOKE PASS", flush=True)
except Exception as error:
    print("DGN-SMOKE FAIL", type(error).__name__, flush=True)
# Leave the final log lines available to the controller before terminateOnExit.
time.sleep(45)
