"""Resolve the same selector grammar as the web client against local assets."""

import json
from collections.abc import Mapping

from dagnet._native import selection_json
from dagnet.engine.constants import ASSET, NAME, TAG
from dagnet.python_nodes.models import AssetDefinition
from dagnet.resources.exceptions import ResourceError


class AssetSelection:
    def __init__(
        self,
        *,
        definitions: Mapping[str, AssetDefinition],
        parents: dict[str, list[str]],
    ) -> None:
        self.definitions = definitions
        self.parents = parents
        self.children: dict[str, list[str]] = {key: [] for key in parents}
        for name, upstream in parents.items():
            for parent in upstream:
                if parent not in self.children:
                    raise ResourceError(f"Missing dependency {parent} for {name}")
                self.children[parent].append(name)

    def select(self, text: str) -> set[str]:
        result: set[str] = set()
        for token in json.loads(selection_json(text)):
            matches: set[str] = set(self.definitions)
            for part in token["parts"]:
                roots: set[str] = self._roots(part)
                expanded: set[str] = set(roots)
                if part["upstream"]:
                    expanded.update(_reach(roots=roots, edges=self.parents))
                if part["downstream"]:
                    expanded.update(_reach(roots=roots, edges=self.children))
                matches &= expanded
            if not matches:
                raise ResourceError(f"Unknown asset selector: {text!r}")
            result.update(matches)
        return result

    def _roots(self, part: dict) -> set[str]:
        if part.get("error"):
            raise ResourceError(part["error"]["message"])
        if part.get("path"):
            start, end = part["path"]
            if start not in self.parents or end not in self.parents:
                return set()
            return _reach(roots={start}, edges=self.children) & _reach(
                roots={end}, edges=self.parents
            )
        name: str = part["value"]
        if part["kind"] in {NAME, ASSET}:
            return {name} & self.parents.keys()
        if part["kind"] == TAG:
            return {
                key
                for key, definition in self.definitions.items()
                if name in definition.tags
            }
        raise ResourceError(f"Unsupported asset selector: {part['kind']}:{name}")


def _reach(*, roots: set[str], edges: dict[str, list[str]]) -> set[str]:
    seen: set[str] = set(roots)
    pending: list[str] = list(roots)
    while pending:
        for neighbor in edges[pending.pop()]:
            if neighbor not in seen:
                pending.append(neighbor)
                seen.add(neighbor)
    return seen
