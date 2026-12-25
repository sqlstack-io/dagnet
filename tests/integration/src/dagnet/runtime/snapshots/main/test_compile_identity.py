"""Compile a project twice around one edit: a node's hash covers its file and every first-party module it reaches."""

import sys
from pathlib import Path

import pytest

from dagnet.cli.main._compile_snapshot import compile_snapshot
from tests.integration.src.dagnet.runtime.snapshots.main._test_types import IdentityCase

FILES: dict[str, str] = {
    "python/nodes/orders.py": (
        "from dagnet.assets import asset\nfrom python.helpers.pricing import price\n\n\n"
        "@asset()\ndef orders(ctx):\n    return price(3)\n"
    ),
    "python/nodes/customers.py": (
        "from dagnet.assets import asset\nfrom python.helpers.client import client\n\n\n"
        "@asset()\ndef customers(ctx):\n    return client.session.get(1)\n"
    ),
    "python/helpers/client.py": (
        "class Client:\n    @property\n    def session(self):\n        raise RuntimeError('not connected')\n\n\n"
        "client = Client()\n"
    ),
    "python/helpers/pricing.py": (
        "from python.helpers.rates import RATE\n\n\ndef price(quantity):\n    return quantity * RATE\n"
    ),
    "python/helpers/rates.py": "RATE = 2\n",
    "python/helpers/unrelated.py": "def other():\n    return 1\n",
}
MODULES: list[str] = [
    "python",
    "python.nodes",
    "python.nodes.orders",
    "python.nodes.customers",
    "python.helpers",
    "python.helpers.pricing",
    "python.helpers.rates",
    "python.helpers.client",
    "python.helpers.unrelated",
]


@pytest.mark.parametrize(
    "test_case",
    [
        IdentityCase(
            "a helper the node calls, in a module it imports",
            edited="python/helpers/pricing.py",
            old="quantity * RATE",
            new="quantity * RATE + 1",
            expected_changed={"asset:orders": True, "asset:customers": False},
        ),
        IdentityCase(
            "a module the helper's module imports",
            edited="python/helpers/rates.py",
            old="RATE = 2",
            new="RATE = 3",
            expected_changed={"asset:orders": True, "asset:customers": False},
        ),
        IdentityCase(
            "a module no node reaches",
            edited="python/helpers/unrelated.py",
            old="return 1",
            new="return 2",
            expected_changed={"asset:orders": False, "asset:customers": False},
        ),
        IdentityCase(
            "a comment in a reached module",
            edited="python/helpers/pricing.py",
            old="def price(quantity):",
            new="# Each order's price.\ndef price(quantity):",
            expected_changed={"asset:orders": False, "asset:customers": False},
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_a_reached_module_edited_when_compiled_again_then_only_nodes_that_reach_it_change(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, test_case: IdentityCase
) -> None:
    # The project sits below a folder named like a virtualenv, and `customers` reads a property that raises when read.
    project: Path = tmp_path / "env" / "shop"
    project.mkdir(parents=True)
    (project / "dagnet_project.toml").write_text(
        'default_target = "local"\n\n[targets.local]\nartifact_store = "file://.dagnet/orders"\n'
    )
    for name, text in FILES.items():
        (project / name).parent.mkdir(parents=True, exist_ok=True)
        (project / name).write_text(text)
    monkeypatch.chdir(project)

    hashes: list[dict[str, str]] = []
    for text in (FILES[test_case.edited], FILES[test_case.edited].replace(test_case.old, test_case.new)):
        (project / test_case.edited).write_text(text)
        # A compile runs in a fresh project interpreter; each compile here must not reuse the last one's modules.
        for module in MODULES:
            monkeypatch.delitem(sys.modules, module, raising=False)
        document: dict = compile_snapshot(name="default", target="local")
        hashes.append({node["id"]: node["source_hash"] for node in document["nodes"]})

    changed: dict[str, bool] = {key: hashes[0][key] != hashes[1][key] for key in test_case.expected_changed}
    assert changed == test_case.expected_changed, test_case.description
