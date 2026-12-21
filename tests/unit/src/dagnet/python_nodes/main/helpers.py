"""Authored discover and asset functions the discovered-result tests check items against."""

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
