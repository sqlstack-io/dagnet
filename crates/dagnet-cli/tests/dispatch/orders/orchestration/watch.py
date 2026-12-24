from dagnet.orchestration import SkipReason, sensor


@sensor(description="Look for new orders.", default_status="paused")
def watch_orders(ctx):
    ctx.cursor = "seen"
    return SkipReason("No new orders")
