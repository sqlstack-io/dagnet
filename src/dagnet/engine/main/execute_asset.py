"""Run a Python asset on a worker and return only its storage identity."""

from collections.abc import Callable, Mapping
from contextlib import ExitStack
from pathlib import Path
from tempfile import TemporaryDirectory

from dagnet.artifacts.classes.artifact_dir import ArtifactDir
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion
from dagnet.engine.classes.asset_context import AssetContext
from dagnet.resources.models import Resources
from dagnet.runtime.asset_io.main.load_input import load_input
from dagnet.runtime.asset_io.main.save_output import save_output


def execute_asset(
    *,
    resources: Resources | None,
    store: BlobStore,
    function: Callable[..., object],
    inputs: Mapping[str, ArtifactVersion],
    version: ArtifactVersion,
    parameters: dict[str, object],
    key: str | None,
) -> ArtifactVersion:
    prefix: str = version_prefix(version)
    arguments: dict[str, object] = {}
    with TemporaryDirectory() as root, ExitStack() as downloads:
        for name, source in inputs.items():
            value: object = load_input(store=store, version=source)
            if isinstance(value, ArtifactDir):
                downloads.callback(value.close)
            arguments[name] = value
        result: object = function(
            AssetContext(Path(root), params=parameters, resources=resources),
            **arguments,
        )
        _ = save_output(store=store, version=version, value=result)
    with store.index.transaction() as db:
        db.execute(
            """
            INSERT INTO dgn_asset_results(base,requested,source,cache_key,digest,cached)
            SELECT base,prefix,prefix,?,digest,0 FROM dgn_artifacts WHERE base=? AND prefix=?
            """,
            (key, store.uri, prefix),
        )
    return version
