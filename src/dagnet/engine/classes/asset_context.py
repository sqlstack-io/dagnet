"""Scratch space scoped to one worker attempt."""

from collections.abc import Callable, Mapping
from contextlib import AbstractContextManager, ExitStack
from pathlib import Path

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.main.component import component
from dagnet.artifacts.models import ArtifactVersion
from dagnet.engine.classes.asset_results import AssetResults
from dagnet.engine.classes.skip_results import SkipResults
from dagnet.engine.classes.base_python_node_context import BasePythonNodeContext
from dagnet.engine.models import PythonNodeResult, PythonNodeSkipResult
from dagnet.python_nodes.types import SkipMode
from dagnet.resources.models import LeasedResources
from dagnet.runtime.execution_limits.classes.cancel_scope import CancelScope


class AssetContext(BasePythonNodeContext, SkipResults[SkipMode, PythonNodeSkipResult], AssetResults[PythonNodeResult]):
    _skip_type: type[PythonNodeSkipResult] = PythonNodeSkipResult
    _skip_mode: type[SkipMode] = SkipMode
    _asset_type: type[PythonNodeResult] = PythonNodeResult

    def __init__(
        self,
        *,
        root: Path,
        cancel_scope: CancelScope,
        vars: dict[str, object],
        store: BlobStore,
        inputs: Mapping[str, ArtifactVersion],
        downloads: ExitStack,
        pinned: bool = False,
        resources: LeasedResources = LeasedResources(),
    ) -> None:
        self._root = root
        self._resources = resources
        self.cancel_scope = cancel_scope
        super().__init__(vars=vars, store=store, inputs=inputs, downloads=downloads, pinned=pinned)

    @property
    def resources(self) -> LeasedResources:
        return self._resources

    def on_cancel(self, callback: Callable[[], object]) -> AbstractContextManager[None]:
        return self.cancel_scope.on_cancel(callback)

    def scratch_dir(self, name: str) -> Path:
        directory: Path = self._root / component(name)
        directory.mkdir(exist_ok=True)
        return directory
