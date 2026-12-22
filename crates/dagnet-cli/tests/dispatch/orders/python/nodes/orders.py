from dagnet.assets import asset


@asset(tags=["daily"])
def orders(ctx, order_source):
    """Read the count from the injected source."""
    return ctx.result(payload={"rows": order_source.order_count})
