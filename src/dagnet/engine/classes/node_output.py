"""Keep concurrent asset output associated with the executing node."""

from collections.abc import Iterator
from contextlib import contextmanager
from contextvars import ContextVar, Token
from types import SimpleNamespace


class NodeOutput:
    current: ContextVar[str] = ContextVar("dagnet_output_node", default="")
    run: ContextVar[tuple[str, str, SimpleNamespace] | None] = ContextVar(
        "dagnet_node_run", default=None
    )

    @staticmethod
    @contextmanager
    def run_scope(
        *, run_id: str, target: str, config: dict
    ) -> Iterator[SimpleNamespace]:
        public: dict = config.copy()
        public.pop("vars", None)
        settings: SimpleNamespace = SimpleNamespace(**public)
        token: Token = NodeOutput.run.set((run_id, target, settings))
        try:
            yield settings
        finally:
            NodeOutput.run.reset(token)

    @staticmethod
    @contextmanager
    def scope(key: str) -> Iterator[None]:
        token: Token[str] = NodeOutput.current.set(key)
        try:
            yield
        finally:
            NodeOutput.current.reset(token)
