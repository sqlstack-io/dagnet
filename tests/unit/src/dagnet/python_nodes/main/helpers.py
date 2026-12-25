"""Authored functions the discovered-result and function identity tests use."""

import sys
import types
from collections.abc import Callable, Iterator
from contextlib import contextmanager

from dagnet.python_nodes.main.apply_asset import apply_asset as asset
from dagnet.python_nodes.main.apply_discover import apply_discover as discover
from dagnet.python_nodes.models import Discovered


@discover(check_every="15m")
def orders_plan() -> Discovered:
    return Discovered(items=())


@asset(for_each=orders_plan)
def step(ctx: object, step_id: str, retries: int = 1, warehouse: object = None) -> None:
    del ctx, step_id, retries, warehouse


def not_discovered() -> None:
    return None


@contextmanager
def generated_function(*, name: str, source: str) -> Iterator[Callable[..., object]]:
    """`name` from `source`, in a loaded module whose code names a file that cannot be read, as generated code does."""

    module: types.ModuleType = types.ModuleType("generated_nodes")
    module.__loader__ = object()  # type: ignore[assignment]
    sys.modules[module.__name__] = module
    try:
        exec(compile(source, "<generated>", "exec"), module.__dict__)
        yield module.__dict__[name]
    finally:
        del sys.modules[module.__name__]
