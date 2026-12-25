// What a graph shows, for its sidebar when nothing is selected. Pure; no side effects.

import type { CatalogNode } from '../catalog/types';

/** How many nodes need building: changed since their last build, and only behind (or downstream of) a change. */
export type NeedsBuilding = { changed: number; behind: number };

/** Counts of the nodes that need building; a node both changed and behind counts once, as changed. */
export function needsBuilding(keys: Iterable<string>, byKey: ReadonlyMap<string, CatalogNode>): NeedsBuilding {
	let changed = 0;
	let behind = 0;
	for (const key of new Set(keys)) {
		const status = byKey.get(key)?.status;
		if (status === 'changed') changed++;
		else if (status === 'behind') behind++;
	}
	return { changed, behind };
}

export type ViewSummary = NeedsBuilding & { total: number; byKind: { kind: string; count: number }[]; failed: number };

/** The nodes in view: how many of each kind, in `kindOrder`, and how many need building or failed. */
export function viewSummary(nodes: readonly CatalogNode[], kindOrder: readonly string[]): ViewSummary {
	const counts = Map.groupBy(nodes, (n) => n.kind);
	const byKind = kindOrder.filter((k) => counts.has(k)).map((kind) => ({ kind, count: counts.get(kind)!.length }));
	return {
		total: nodes.length,
		byKind,
		...needsBuilding(nodes.map((n) => n.key), new Map(nodes.map((n) => [n.key, n]))),
		failed: nodes.filter((n) => n.status === 'failed').length
	};
}
