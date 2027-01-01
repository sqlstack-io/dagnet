"""Keep the read marker out of the envelope's dataclass fields and serialized form."""

from dagnet.engine.constants import VERSION_FIELDS, VERSION_READ


class ObservedResult:
    __slots__ = ("_observation",)

    def __getattribute__(self, name: str) -> object:
        if name in VERSION_FIELDS:
            observation: dict | None = getattr(self, "_observation", None)
            if observation is not None:
                observation["read_mode"] = VERSION_READ
        return object.__getattribute__(self, name)
