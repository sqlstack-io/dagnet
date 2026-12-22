"""Keep concurrent asset output associated with the executing node."""

from collections.abc import Iterator
from contextlib import contextmanager
from contextvars import ContextVar, Token


class NodeOutput:
    current: ContextVar[str] = ContextVar("dagnet_output_node", default="")

    @staticmethod
    @contextmanager
    def scope(key: str) -> Iterator[None]:
        token: Token[str] = NodeOutput.current.set(key)
        try:
            yield
        finally:
            NodeOutput.current.reset(token)
