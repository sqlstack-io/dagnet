import sys
from pathlib import Path

import pytest


@pytest.fixture
def project(tmp_path: Path) -> list[str]:
    config: Path = tmp_path / "dagnet.toml"
    config.write_text("""
[targets.dev]
artifact_store = "file://outputs"
[resources.profiles.small]
cpu = 1
memory = "1Gi"
[resources.profiles.large]
cpu = 3
gpu = 1
gpu_memory = "12Gi"
selector = {"gpu.model" = ["A100"]}
""")
    jobs: Path = tmp_path / "orchestration/jobs"
    jobs.mkdir(parents=True)
    (jobs / "orders.toml").write_text("""
select = "+summary"
[settings]
resources = ["memory=2Gi"]
""")
    (tmp_path / "project.py").write_text("""
from dagnet import asset, Resources

@asset(resources="small", tags=["prep"])
def orders(ctx):
    raise AssertionError("asset executed while planning")

@asset(depends_on=orders, resources=Resources(cpu=2, gpu=0.25), tags=["batch"])
def summary(ctx, orders):
    return orders

@asset()
def inventory(ctx):
    return 3
""")
    return [
        str(Path(sys.executable).with_name("dgn")),
        "plan",
        "--project",
        str(config),
        "--target",
        "dev",
        "--json",
    ]
