"""Exercise the installed package outside the source tree."""

from importlib import import_module
from importlib.metadata import version
from importlib.util import find_spec
from pkgutil import walk_packages
from types import SimpleNamespace

import dagnet
from dagnet import _native
from dagnet.orchestration_declarations.models.authoring import Calendar
from dagnet.provider.classes.provider import Provider
from dagnet.runtime.output_capture.constants import COMMAND_OUTPUT_PRODUCER_VERSION

assert find_spec("sqlbuild") is None
for module in walk_packages(dagnet.__path__, "dagnet."):
    import_module(module.name)


class OrderStore(Provider):
    batch_size: int


assert OrderStore.name() == "order_store"
assert OrderStore(batch_size=17).batch_size == 17
assert COMMAND_OUTPUT_PRODUCER_VERSION == version("dagnet")
calendar = Calendar(name="daily", description="Daily orders", horizon="1d")
assert calendar._declared_at[0] == __file__
assert _native.chunk_command_output_text(text="a雪🙂x", max_bytes=4) == ("a雪", "🙂", "x")
policy = SimpleNamespace(initial_delay_seconds=2, backoff_multiplier=3, max_delay_seconds=10, jitter=False)
assert [_native.retry_delay_seconds(retry_policy=policy, retry_index=i) for i in range(3)] == [2, 6, 10]
