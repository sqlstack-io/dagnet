from dagnet.assets import asset


@asset(
    tags=["daily"],
    columns=[{"name": "rows", "type": "integer", "description": "Orders counted"}],
    column_lineage={"rows": [{"node": "order_feed", "column": "order_count"}]},
)
def orders(ctx, order_source):
    """Read the count from the injected source."""
    return ctx.result(payload={"rows": order_source.order_count})
