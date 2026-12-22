"""Scratch space scoped to one worker attempt."""

from collections.abc import Callable, Mapping
from contextlib import ExitStack
from pathlib import Path

from dagnet.artifacts.classes.artifact_dir import ArtifactDir
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.component import component
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.engine.models import NodeResultEnvelope, PythonNodeResult
from dagnet.provider.classes.session import ProviderSession, shared_session
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.models import AssetDefinition
from dagnet.runtime.asset_io.main.load_input import load_input


class AssetContext:
    def __init__(
        self,
        *,
        root: Path,
        vars: dict[str, object],
        store: BlobStore,
        inputs: Mapping[str, ArtifactVersion],
        downloads: ExitStack,
    ) -> None:
        self._root = root
        self.vars = vars
        session: ProviderSession | None = shared_session.get()
        self.providers = session.providers if session else None
        self._store = store
        self._inputs = inputs
        self._downloads = downloads
        self._loaded: dict[str, NodeResultEnvelope] = {}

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
        prefix: str = version_prefix(source)
        head, _, tail = prefix.partition("/v=")
        pattern: str = f"{head}/v={'?' * 36}{tail[36:]}"
        with self._store.index.transaction() as db:
            rows: list[tuple[str]] = db.execute(
                """SELECT prefix FROM dgn_artifacts
                   WHERE base=? AND status='committed' AND prefix GLOB ?
                   ORDER BY committed_at DESC, prefix DESC LIMIT ?""",
                (self._store.uri, pattern, limit),
            ).fetchall()
        return tuple(self._read(self._store.manifest(key)) for (key,) in rows)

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

    def scratch_dir(self, name: str) -> Path:
        directory: Path = self._root / component(name)
        directory.mkdir(exist_ok=True)
        return directory
