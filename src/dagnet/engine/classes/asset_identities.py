"""Separate current definitions from the versions actually consumed by a selection."""

import hashlib
import json
from dataclasses import asdict, replace
from pathlib import Path

from dagnet._native import asset_version_hashes
from dagnet.artifacts.constants import RESULT_RUNTIME
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.python_nodes.main.python_identity import python_identity
from dagnet.python_nodes.models import AssetDefinition, PythonNodeIdentity


class AssetIdentities:
    def __init__(
        self, *, plan: AssetPlan, root: Path, config: str, recorded: dict[str, str]
    ) -> None:
        self.definitions: dict[str, dict] = {}
        nodes: list[tuple[str, list[str], str]] = []
        for name, definition in plan.assets.items():
            parents: list[str] = plan.parents[name]
            settings: dict = self._settings(definition=definition, parents=parents)
            identity: PythonNodeIdentity = python_identity(
                node_type="asset", node_name=name, function=plan.functions[name],
                project_dir=root, decorator_config=settings,
            )
            local: str = self._digest([identity.version_hash, config, RESULT_RUNTIME])
            nodes.append((name, parents, local))
            self.definitions[name] = {
                "definition_hash": identity.definition_hash,
                "definition_json": {
                    "source_hash": identity.source_hash,
                    "decorator_hash": self._digest(settings),
                },
                "metadata_json": {
                    "python_hash": identity.version_hash,
                    "config_hash": config,
                    "runtime": RESULT_RUNTIME,
                    "local_hash": local,
                },
            }
        self.expected, self.written = asset_version_hashes(nodes, plan.order, recorded)
        self.complete: set[str] = set(recorded)

    def bind(self, *, name: str, parents: list[str]) -> str | None:
        if not self.complete.issuperset(parents):
            return None
        return self.written[name]

    @staticmethod
    def _settings(*, definition: AssetDefinition, parents: list[str]) -> dict:
        settings: dict = asdict(replace(definition, depends_on=(), resources=None))
        settings["depends_on"] = parents
        if definition.retry is not None:
            settings["retry"]["retry_on"] = [
                f"{error.__module__}.{error.__qualname__}" for error in definition.retry.retry_on
            ]
        resources: object = definition.resources
        settings["resources"] = (
            resources if definition.resources is None or isinstance(definition.resources, str)
            else definition.resources.model_dump(mode="json")
        )
        return settings

    @staticmethod
    def _digest(value: object) -> str:
        data: str = json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False)
        return hashlib.sha256(data.encode()).hexdigest()
