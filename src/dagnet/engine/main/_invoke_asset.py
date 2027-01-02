"""Apply retry limits only to user code, never replay a store write."""

from collections.abc import Callable
from copy import deepcopy
from threading import Event
from time import monotonic

from dagnet.engine.classes.asset_context import AssetContext
from dagnet.engine.classes.check_context import CheckContext
from dagnet.engine.main.stops_build import stops_build
from dagnet.provider.main.runtime import invoke_with_providers
from dagnet.python_nodes.main.calculate_retry_delay import calculate_retry_delay
from dagnet.python_nodes.models import RetryPolicy
from dagnet.runtime.execution_limits.classes.cancel_scope import CancelScope
from dagnet.runtime.execution_limits.main.enforce_execution_deadline import (
    enforce_execution_deadline,
)
from dagnet.runtime.observability.classes.operation_lifecycle import (
    OperationLifecycle,
    publish_retry_scheduled,
)


def invoke_asset(
    *,
    function: Callable[..., object],
    new_context: Callable[[int], AssetContext | CheckContext],
    retry: RetryPolicy | tuple[int, int] | None,
    scope: CancelScope,
    item_args: dict[str, object] | None = None,
) -> object:
    if isinstance(retry, tuple):
        retry = RetryPolicy(
            max_attempts=retry[0],
            initial_delay_seconds=retry[1],
            backoff_multiplier=1,
            max_delay_seconds=None,
            jitter=False,
        )
    start: float = monotonic()
    attempt: int = 1
    while True:
        enforce_execution_deadline()
        context: AssetContext | CheckContext = new_context(attempt)
        with OperationLifecycle(
            operation_kind="python_node",
            operation_name="python_check" if isinstance(context, CheckContext) else "python_asset",
            metadata={"attempt_number": attempt},
        ) as operation:
            try:
                return invoke_with_providers(
                    function=function, context=context, providers=context.providers,
                    supplied_kwargs=deepcopy(item_args) if item_args else None,
                )
            except Exception as error:
                if (
                    scope.cancelled
                    or stops_build(error)
                    or retry is None
                    or not isinstance(error, retry.retry_on)
                    or attempt >= retry.max_attempts
                ):
                    raise
                operation.failed(error=error)
                delay: float = calculate_retry_delay(
                    retry_policy=retry, retry_index=attempt - 1
                )
                if (
                    retry.max_elapsed_seconds is not None
                    and monotonic() - start + delay > retry.max_elapsed_seconds
                ):
                    raise
                publish_retry_scheduled(
                    failed_attempt_number=attempt,
                    next_attempt_number=attempt + 1,
                    delay_ms=max(0, round(delay * 1000)),
                    error=error,
                )
        wake: Event = Event()
        with scope.on_cancel(wake.set):
            if wake.wait(delay):
                raise KeyboardInterrupt
        attempt += 1
