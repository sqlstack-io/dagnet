import os
import subprocess
from pathlib import Path


def checkout(project: Path, branch: str) -> None:
    (wheel,) = Path(os.environ.get("DGN_WHEEL_DIR", "dist/test")).glob("dagnet-*.whl")
    jobs: Path = project / "orchestration/jobs"
    jobs.mkdir(parents=True)
    (jobs / "orders.toml").write_text('select="orders"')
    (project / "roles.toml").write_text('role="admin"')
    (project / "dagnet.toml").write_text(
        '[targets.dev]\nartifact_store="file://outputs"'
    )
    (project / "project.py").write_text(
        "from dagnet import asset\n@asset()\ndef orders(ctx): return 42\n"
    )
    (project / "pyproject.toml").write_text(
        '[project]\nname="orders"\nversion="0.1.0"\nrequires-python=">=3.12"\n'
        f'dependencies=["dagnet"]\n[tool.uv.sources]\ndagnet={{path="{wheel.resolve().as_posix()}"}}\n'
    )
    subprocess.run(["uv", "lock"], cwd=project, check=True)
    subprocess.run(["git", "init", "-b", branch], cwd=project, check=True)
