"""Run a Python asset on a worker and return only its storage identity."""

from collections.abc import Callable, Mapping
from uuid import UUID

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.constants import DEFAULT_SNAPSHOT
from dagnet.artifacts.models import ArtifactVersion
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.engine.classes.asset_identities import AssetIdentities
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.engine.classes.result_history import ResultHistory
from dagnet.engine.main.prepare_asset import prepare_asset
from dagnet.engine.models import PythonNodeSkipResult
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.models import AssetDefinition


def run_asset(
    *,
    store: BlobStore,
    function: Callable[..., object],
    run_id: UUID,
    inputs: Mapping[str, ArtifactVersion],
    item: str | None = None,
    vars: dict[str, object] | None = None,
    config_fingerprint: str = "",
    reuse: bool = False,
    snapshot: str = DEFAULT_SNAPSHOT,
) -> ArtifactVersion | PythonNodeSkipResult:
    definition: AssetDefinition | None = read_asset_definition(function)
    if definition is None:
        raise ArtifactError("Expected an @asset function")
    plan: AssetPlan = AssetPlan(
        [*(parent for parent in definition.depends_on if callable(parent)), function],
        select=definition.name, exclude="", no_audits=True, target="local", targets={"local"},
    )
    history: ResultHistory = ResultHistory(store=store, target="local", reuse=dict.fromkeys(plan.order, "--reuse") if reuse else {})
    identities: AssetIdentities = AssetIdentities(
        plan=plan, root=store.index.database.parent, config=config_fingerprint,
        recorded={name: value for name, source in inputs.items() if (value := history.producer(source))},
    )
    graph: str | None = identities.bind(name=definition.name, parents=plan.parents[definition.name])
    task: ArtifactVersion | Callable[[], ArtifactVersion | PythonNodeSkipResult] = (
        prepare_asset(
            store=store,
            function=function,
            version=ArtifactVersion(
                asset=definition.name,
                run_id=run_id,
                retention=definition.retention,
                item=item,
                snapshot=snapshot,
            ),
            inputs=inputs,
            config=(vars or {}, config_fingerprint),
            evidence=(history, {**identities.definitions[definition.name], "version_hash": graph}, identities.expected[definition.name]),
        )
    )
    return task if isinstance(task, ArtifactVersion) else task()
