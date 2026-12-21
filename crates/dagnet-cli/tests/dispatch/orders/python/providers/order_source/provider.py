from dagnet.provider.classes.provider import Provider


class OrderSource(Provider):
    """Order count supplied by this installation."""

    order_count: int
