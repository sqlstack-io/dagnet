from dagnet.orchestration import SkipReason, sensor


@sensor(description="Look for new orders.", minimum_interval_seconds=5)
def watch_orders(ctx):
    ctx.cursor = "seen"
    return SkipReason("No new orders")
