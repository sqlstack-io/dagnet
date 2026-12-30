"""Keep concurrent asset output associated with the executing node."""

from collections.abc import Iterator
from contextlib import contextmanager
from contextvars import ContextVar, Token
from types import SimpleNamespace

from dagnet.engine.constants import CANCEL_GRACE_SECONDS
from dagnet.python_nodes.main.cancel_grace_seconds import cancel_grace_seconds


class NodeOutput:
    grace: ContextVar[float] = ContextVar("dagnet_cancel_grace", default=CANCEL_GRACE_SECONDS)
    current: ContextVar[str] = ContextVar("dagnet_output_node", default="")
    run: ContextVar[tuple[str, str, SimpleNamespace] | None] = ContextVar(
        "dagnet_node_run", default=None
    )

    @staticmethod
    @contextmanager
    def run_scope(
        *, run_id: str, target: str, config: dict
    ) -> Iterator[SimpleNamespace]:
        public: dict = config["targets"][target].copy()
        public.pop("vars", None)
        grace: str | None = public.get("execution_limits", {}).get(
            "cancel_grace", config.get("settings", {}).get("cancel_grace")
        )
        limit: Token[float] = NodeOutput.grace.set(
            cancel_grace_seconds(cancel_grace=grace) or CANCEL_GRACE_SECONDS
        )
        settings: SimpleNamespace = SimpleNamespace(**public)
        token: Token = NodeOutput.run.set((run_id, target, settings))
        try:
            yield settings
        finally:
            NodeOutput.run.reset(token)
            NodeOutput.grace.reset(limit)

    @staticmethod
    @contextmanager
    def scope(key: str) -> Iterator[None]:
        token: Token[str] = NodeOutput.current.set(key)
        try:
            yield
        finally:
            NodeOutput.current.reset(token)
