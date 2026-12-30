import hashlib
import json
import runpy
from dataclasses import asdict
from pathlib import Path
from typing import Any

import pytest

from dagnet.python_nodes.exceptions import PythonNodeDiscoveryError
from dagnet.python_nodes.main.function_identity import function_identity
from dagnet.python_nodes.main.identity_pass import identity_pass
from dagnet.python_nodes.main.python_identity import python_identity
from dagnet.python_nodes.models import PythonNodeIdentity
from tests.unit.src.dagnet.python_nodes.main._test_types import SharedSourceCase, UnreadableSourceCase
from tests.unit.src.dagnet.python_nodes.main.helpers import generated_function


@pytest.mark.parametrize(
    "test_case",
    [
        UnreadableSourceCase(
            "a function generated from text",
            name="orders",
            source="def orders(ctx):\n    return 1\n",
            expected_error="orders has no readable source",
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_a_function_without_readable_source_when_identified_then_it_is_refused(
    test_case: UnreadableSourceCase,
) -> None:
    with generated_function(name=test_case.name, source=test_case.source) as function:
        with pytest.raises(PythonNodeDiscoveryError, match=test_case.expected_error):
            function_identity(function)


@pytest.mark.parametrize(
    "test_case",
    [
        SharedSourceCase(
            "shared Unicode source",
            'def first():\n    return "café"\n\ndef second():\n    return first()\n',
            expected_paths=["orders.py"],
        ),
        SharedSourceCase(
            "shared import",
            'def first():\n    import amounts\n    return amounts.tax\n\ndef second():\n    return first()\n',
            expected_paths=["amounts.py", "orders.py"],
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_shared_code_when_identifying_nodes_then_version_bytes_stay_canonical(
    test_case: SharedSourceCase, tmp_path: Path
) -> None:
    source: Path = tmp_path / "orders.py"
    source.write_text(test_case.source, encoding="utf-8")
    (tmp_path / "amounts.py").write_text("tax = 2\n", encoding="utf-8")
    functions: dict[str, Any] = runpy.run_path(str(source))
    with identity_pass():
        for name in ("first", "second"):
            identity: PythonNodeIdentity = python_identity(
                node_type="asset", node_name=name, function=functions[name], project_dir=tmp_path, decorator_config={}
            )
            assert [item.source_path for item in identity.dependencies] == test_case.expected_paths
            rows: list[dict[str, object]] = [asdict(item) for item in identity.dependencies]
            assert identity.metadata_json == json.dumps({"dependencies": rows}, sort_keys=True, separators=(",", ":"))
            payload: dict[str, object] = {"definition_hash": identity.definition_hash, "dependencies": rows}
            encoded: bytes = json.dumps(payload, sort_keys=True, separators=(",", ":")).encode()
            assert identity.version_hash == hashlib.sha256(encoded).hexdigest()
