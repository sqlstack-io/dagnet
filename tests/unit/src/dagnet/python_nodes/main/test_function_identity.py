import pytest

from dagnet.python_nodes.exceptions import PythonNodeDiscoveryError
from dagnet.python_nodes.main.function_identity import function_identity
from tests.unit.src.dagnet.python_nodes.main._test_types import UnreadableSourceCase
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
