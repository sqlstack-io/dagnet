"""Build skip signals with the host's result and mode classes."""

from dagnet.engine.types import SkipResult


class SkipResults[ModeT: str, ResultT: SkipResult]:
    _skip_type: type[ResultT]
    _skip_mode: type[ModeT]

    def skip(
        self,
        *,
        reason: str,
        mode: ModeT | str = "soft",
        metadata: dict[str, object] | None = None,
    ) -> ResultT:
        """Return a skip signal for the current Python node."""

        return self._skip_type(
            reason=reason,
            mode=self._skip_mode(mode),
            metadata={} if metadata is None else metadata,
        )
