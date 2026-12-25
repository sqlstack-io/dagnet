// Column lineage from what nodes declare: each column names the upstream columns it comes from. A node's column
// lineage is every column its columns come from, transitively, and every column of another node that comes from
// one of them; downstream is found by scanning the other nodes' declarations. Pure.

import { shortName } from '../discovered-labels';
import type { ColumnLineage, NodeBuildStatus } from '../catalog/types';

/** A node with its declared columns and, per column, the upstream columns it comes from. */
export type DeclaringNode = {
	key: string;
	kind: string;
	status: NodeBuildStatus | null;
	columns: { name: string; type: string | null }[];
	lineage: Readonly<Record<string, readonly { node: string; column: string }[]>>;
};

type ModelStatus = ColumnLineage['models'][number]['status'];

const STATUS: Record<NodeBuildStatus, ModelStatus> = { current: 'ok', failed: 'fail', changed: 'stale', behind: 'stale', not_built: 'none', source: 'src' };

/** `focal`'s declared column lineage; null when it declares no columns. */
export function declaredColumnLineage(nodes: readonly DeclaringNode[], focal: string): ColumnLineage | null {
	const byKey = new Map(nodes.map((n) => [n.key, n]));
	const self = byKey.get(focal);
	if (!self?.columns.length) return null;
	/** Each declared edge as [upstream column, downstream column], both `node.column`. */
	const declared: [string, string][] = nodes.flatMap((n) =>
		Object.entries(n.lineage).flatMap(([column, refs]) => refs.map((r) => [`${r.node}.${r.column}`, `${n.key}.${column}`] as [string, string]))
	);
	const own = self.columns.map((c) => `${focal}.${c.name}`);
	const cols = new Set(own);
	const edges = new Map<string, [string, string]>();
	/** Upstream (`0`) or downstream (`1`) from the focal node's own columns, so a sibling reader of an upstream column stays out. */
	const walk = (from: 0 | 1) => {
		let frontier = own;
		const seen = new Set(frontier);
		while (frontier.length) {
			const next: string[] = [];
			for (const edge of declared) {
				if (!frontier.includes(edge[1 - from])) continue;
				edges.set(edge.join('\n'), edge);
				const reached = edge[from];
				if (!seen.has(reached)) {
					seen.add(reached);
					next.push(reached);
				}
			}
			frontier = next;
		}
		for (const c of seen) cols.add(c);
	};
	walk(0);
	walk(1);

	const nodeOf = (col: string) => col.slice(0, col.indexOf('.'));
	const columnOf = (col: string) => col.slice(col.indexOf('.') + 1);
	const reached = new Map<string, Set<string>>();
	for (const c of cols) {
		const key = nodeOf(c);
		if (!reached.has(key)) reached.set(key, new Set());
		reached.get(key)!.add(columnOf(c));
	}
	const models = [...reached].map(([key, names]) => {
		const node = byKey.get(key);
		const listed = node?.columns ?? [];
		const unlisted = [...names].filter((name) => !listed.some((c) => c.name === name)).map((name) => ({ name, type: null }));
		return {
			id: key,
			name: shortName(key),
			kind: node?.kind ?? key.slice(0, Math.max(0, key.indexOf(':'))),
			status: node?.status ? STATUS[node.status] : 'none',
			columns: [...listed, ...unlisted].map((c) => ({ name: c.name, type: c.type ?? '' }))
		};
	});
	return {
		models,
		edges: [...edges.values()].map(([up, down]) => [up, down, columnOf(up) === columnOf(down) ? 'passthrough' : 'rename']),
		sql: {},
		expressions: {}
	};
}
