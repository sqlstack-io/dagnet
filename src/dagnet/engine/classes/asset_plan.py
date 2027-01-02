"""Resolve asset selection without running nodes or opening a store."""

import json
from collections.abc import Callable, Iterable
from dataclasses import replace

from dagnet._native import asset_order, named_jobs, resource_overrides
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.engine.constants import UNKNOWN_TARGET_CODE
from dagnet.engine.main._asset_declarations import asset_declarations
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.models import AssetDefinition, CheckDefinition
from dagnet.resources.main.read_resource_profiles import read_resource_profiles
from dagnet.resources.models import Resources


class AssetPlan:
    def __init__(
        self,
        functions: Iterable[Callable[..., object]],
        *,
        select: str,
        exclude: str,
        no_audits: bool,
        target: str,
        targets: set[str],
        checks_only: bool = False,
        only: set[str] | None = None,
        resources: tuple[object, list[str], dict[str, list[str]]] | None = None,
        job_nodes: tuple[dict, dict, dict, set[str]] | None = None,
    ) -> None:
        resource_profiles, overrides, defaults = resources or (None, [], {})
        profiles: dict[str, Resources] = read_resource_profiles(resource_profiles)
        self.profiles = {
            k: v.model_dump(exclude_defaults=True) for k, v in profiles.items()
        }
        self.resource_overrides: dict[str, dict] = {}
        self.resources: dict[str, dict[str, object]] = {}
        self.off_target: dict[str, str] = {}
        self.assets: dict[str, AssetDefinition] = {}
        self.functions: dict[str, Callable[..., object]] = {}
        self.parents: dict[str, list[str]] = {}
        self.checks: dict[str, CheckDefinition] = {}
        tags: dict[str, tuple[str, ...]] = {}
        for function, definition in asset_declarations(functions):
            name: str = definition.name
            if name in self.functions:
                raise ArtifactError(f"Duplicate asset: {name}")
            for declared in definition.targets:
                if declared not in targets:
                    raise ArtifactError(
                        f"D{UNKNOWN_TARGET_CODE:03}: {name}: unknown target {declared}"
                    )
            if definition.targets and target not in definition.targets:
                self.off_target[name] = (
                    f"not on this target (only {', '.join(definition.targets)})"
                )
            self.functions[name] = function
            if isinstance(definition, CheckDefinition):
                self.checks[name] = definition
            else:
                producer: str | None = getattr(function, "__dagnet_runtime_producer__", None)
                self.assets[name] = replace(definition, for_each=producer) if producer else definition
                request: Resources | str | None = definition.resources
                if isinstance(request, str):
                    if request not in profiles:
                        raise ArtifactError(
                            f"Unknown resource profile for {name}: {request}"
                        )
                    request = profiles[request]
                if request is not None:
                    self.resources[name] = request.model_dump(exclude_defaults=True)
            tags[name] = definition.tags
            self.parents[name] = []
            for dependency in definition.depends_on:
                parent: AssetDefinition | None = (
                    read_asset_definition(dependency) if callable(dependency) else None
                )
                if parent is None:
                    raise ArtifactError(f"Expected a local asset dependency for {name}")
                self.parents[name].append(parent.name)
        self.successors: dict[str, list[str]] = {key: [] for key in self.functions}
        for key, parents in self.parents.items():
            for upstream in parents:
                if upstream not in self.successors:
                    raise ArtifactError(f"Missing dependency {upstream} for {key}")
                self.successors[upstream].append(key)
        jobs, groups, retries, reuse_jobs = job_nodes or ({}, {}, {}, set())
        order: list[str]
        order, self.retries = (
            asset_order(
                list(self.parents.items()),
                tags,
                (
                    set(self.checks),
                    (jobs, groups, retries),
                    {k for k, asset in self.assets.items() if asset.retry is not None},
                ),
                (select, exclude, checks_only),
            )
            if self.functions or select
            else ([], {})
        )
        if only is not None:
            order = [key for key in order if key in only or key not in self.checks]
        self.order: list[str] = [key for key in order if key not in self.checks]
        self.check_order: list[str] = (
            [] if no_audits else [key for key in order if key in self.checks]
        )
        self.reuse: dict[str, str] = {}
        if overrides or any(defaults.values()) or reuse_jobs:
            self._apply_settings(
                tags=tags,
                declarations=(jobs, groups),
                reuse_jobs=reuse_jobs,
                overrides=overrides,
                defaults=defaults,
            )

    def _apply_settings(
        self,
        *,
        tags: dict,
        declarations: tuple[dict, dict],
        reuse_jobs: set[str],
        overrides: list[str],
        defaults: dict[str, list[str]],
    ) -> None:
        def scope(selector: str) -> list[str]:
            jobs, groups = declarations
            selector, _ = named_jobs(selector, set(jobs), groups)
            return asset_order(
                list(self.parents.items()),
                tags,
                (
                    set(self.checks),
                    (
                        {k: (s, e, False) for k, (s, e, _) in jobs.items()},
                        groups,
                        {},
                    ),
                    set(),
                ),
                (selector, "", False),
            )[0]

        assets: dict = {
            k: self.resources.get(k) for k in self.order if k not in self.off_target
        }
        values: list[tuple[str, set[str] | None]] = []
        for job, entries in defaults.items():
            if entries or job in reuse_jobs:
                keys: set[str] = set(scope(f"job:{job}"))
                if job in reuse_jobs:
                    self.reuse.update(dict.fromkeys(assets.keys() & keys, "job"))
                if not keys.isdisjoint(assets):
                    values.extend((entry, keys) for entry in entries)
        values.extend((entry, None) for entry in overrides)
        if not values:
            return
        self.resource_overrides = json.loads(
            resource_overrides(json.dumps([assets, self.profiles]), values, scope)
        )
        for name, change in self.resource_overrides.items():
            if change["after"] is not None:
                self.resources[name] = change["after"]
