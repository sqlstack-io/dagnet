from dagnet.providers import Provider


class OrderSource(Provider):
    """Order count supplied by this installation."""

    order_count: int
