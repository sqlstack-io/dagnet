"""Scratch space scoped to one worker attempt."""

from collections.abc import Callable, Mapping
from contextlib import AbstractContextManager, ExitStack
from pathlib import Path

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.main.component import component
from dagnet.artifacts.models import ArtifactVersion
from dagnet.engine.classes.base_python_node_context import BasePythonNodeContext
from dagnet.engine.models import PythonNodeResult, PythonNodeSkipResult
from dagnet.python_nodes.types import SkipMode
from dagnet.runtime.execution_limits.classes.cancel_scope import CancelScope


class AssetContext(BasePythonNodeContext):
    def __init__(
        self,
        *,
        root: Path,
        cancel_scope: CancelScope,
        vars: dict[str, object],
        store: BlobStore,
        inputs: Mapping[str, ArtifactVersion],
        downloads: ExitStack,
    ) -> None:
        self._root = root
        self.cancel_scope = cancel_scope
        super().__init__(vars=vars, store=store, inputs=inputs, downloads=downloads)

    def on_cancel(self, callback: Callable[[], object]) -> AbstractContextManager[None]:
        return self.cancel_scope.on_cancel(callback)

    def skip(
        self,
        *,
        reason: str,
        mode: SkipMode | str = SkipMode.SOFT,
        metadata: dict[str, object] | None = None,
    ) -> PythonNodeSkipResult:
        """Return a skip signal for the current Python node."""

        return PythonNodeSkipResult(
            reason=reason,
            mode=SkipMode(mode),
            metadata={} if metadata is None else metadata,
        )

    def result(
        self,
        *,
        payload: object | None = None,
        metadata: dict[str, object] | None = None,
        materialized: bool | None = None,
    ) -> PythonNodeResult:
        return PythonNodeResult(
            payload=payload, metadata=metadata or {}, materialized=materialized
        )

    def scratch_dir(self, name: str) -> Path:
        directory: Path = self._root / component(name)
        directory.mkdir(exist_ok=True)
        return directory
