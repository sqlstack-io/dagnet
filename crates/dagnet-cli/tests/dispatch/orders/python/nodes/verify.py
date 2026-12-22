from python.nodes.orders import orders

from dagnet.checks import check


@check(depends_on=orders, tags=["daily"])
def counted(ctx):
    """Check the persisted result from the other module."""
    count = ctx.result_of(orders).payload["rows"]
    print(f"verified {count} orders", flush=True)
    return count == 17
