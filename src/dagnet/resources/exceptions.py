class InventoryError(ValueError):
    """A worker cannot advertise its hardware."""


class MemoryLimitExceeded(RuntimeError):
    def __init__(self, *, used_bytes: int, leased_bytes: int) -> None:
        self.used_bytes = used_bytes
        self.leased_bytes = leased_bytes
        super().__init__(
            f"Memory limit exceeded: used {used_bytes} bytes, leased {leased_bytes} bytes"
        )
