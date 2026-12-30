"""Read persisted results from declared upstream assets."""

import logging
from collections.abc import Callable, Mapping
from contextlib import ExitStack
from types import SimpleNamespace

from dagnet.artifacts.classes.artifact_dir import ArtifactDir
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.engine.classes.node_output import NodeOutput
from dagnet.engine.main._result_history import result_history
from dagnet.engine.models import NodeResultEnvelope
from dagnet.provider.classes.session import ProviderSession, shared_session
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.models import AssetDefinition
from dagnet.runtime.asset_io.main.load_input import load_input


class BasePythonNodeContext:
    def __init__(
        self,
        *,
        vars: dict[str, object],
        store: BlobStore,
        inputs: Mapping[str, ArtifactVersion],
        downloads: ExitStack,
        pinned: bool = False,
    ) -> None:
        self.vars = vars
        self.run_id, self.target, self.target_config = NodeOutput.run.get() or (
            None,
            None,
            SimpleNamespace(),
        )
        self.logger = logging.Logger("dagnet.node", level=logging.INFO)
        self.logger.addHandler(logging.StreamHandler())
        self.log = self.logger
        session: ProviderSession | None = shared_session.get()
        self.providers = session.providers if session else None
        self._store = store
        self._inputs = inputs
        self._pinned = pinned
        self._downloads = downloads
        self._loaded: dict[str, NodeResultEnvelope] = {}

    def _source(self, node_function: Callable[..., object]) -> ArtifactVersion:
        definition: AssetDefinition | None = read_asset_definition(node_function)
        if definition is None or definition.name not in self._inputs:
            raise ArtifactError(
                "Declare the upstream asset in depends_on before reading it"
            )
        return self._inputs[definition.name]

    def result_of(self, node_function: Callable[..., object]) -> NodeResultEnvelope:
        source: ArtifactVersion = self._source(node_function)
        return self._read(self._store.manifest(version_prefix(source)))

    def results_of(
        self, node_function: Callable[..., object], *, limit: int
    ) -> tuple[NodeResultEnvelope, ...]:
        if limit < 1:
            raise ArtifactError("limit must be positive")
        source: ArtifactVersion = self._source(node_function)
        current: tuple[NodeResultEnvelope, ...] = ()
        if self._pinned:
            current = (self.result_of(node_function),)
            if limit == 1:
                return current
        return current + tuple(
            self._read(item)
            for item in result_history(
                store=self._store,
                source=source,
                limit=limit - len(current),
                before=current[0].ts if current else None,
            )
        )

    def _read(self, manifest: Manifest) -> NodeResultEnvelope:
        source: ArtifactVersion = manifest.version
        key: str = version_prefix(source)
        if key not in self._loaded:
            value: object = load_input(store=self._store, version=source)
            if isinstance(value, ArtifactDir):
                self._downloads.callback(value.close)
            self._loaded[key] = NodeResultEnvelope(
                node_type="asset",
                node_name=source.asset,
                run_id=str(source.run_id),
                status="success",
                payload=value,
                metadata=manifest.metadata,
                materialized=manifest.materialized,
                error_message=None,
                ts=manifest.committed_at,
            )
        return self._loaded[key]
