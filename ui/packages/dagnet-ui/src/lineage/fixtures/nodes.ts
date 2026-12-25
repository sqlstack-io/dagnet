// Test fixtures: hand-built catalog nodes with what a host and its server would give their fields, unless they
// already have them. Only tests import this; pages never work a status or a folder out.

import type { CatalogNode, NodeBuildStatus } from '../../catalog/types';

/** A node as the tests write it: the shared fields they leave out are filled in by `withServerStatus`. */
export type TestNode = Omit<CatalogNode, 'folder' | 'kindLine' | 'icon' | 'status' | 'statusAt'> &
	Partial<Pick<CatalogNode, 'folder' | 'kindLine' | 'icon' | 'status' | 'statusAt'>> & { lastBuild?: { builtAt: string } | null };

/** The folder a SQL project layout gives a file: below `sql/models/`, other SQL below `sql/`, Python below `python/nodes/`. */
function folderOfPath(node: Pick<CatalogNode, 'kind' | 'path'>): string {
	const dir = node.kind === 'source' ? node.path.replace(/\.[^./]+$/, '') : node.path.slice(0, Math.max(0, node.path.lastIndexOf('/')));
	const below = (root: string) => (dir === root ? '' : dir.startsWith(`${root}/`) ? dir.slice(root.length + 1) : null);
	const model = below('sql/models');
	if (model !== null) return model || 'models';
	const python = below('python/nodes');
	if (python !== null) return python ? `python/${python}` : 'python';
	return below('sql') || (node.kind === 'source' ? 'sources' : dir || 'models');
}

/** `node` with the server's status for its outcome, stale reasons and build, and its folder from its path. */
export function withServerStatus(node: TestNode | CatalogNode): CatalogNode {
	const filled = { folder: folderOfPath(node), kindLine: node.kind, icon: node.kind, ...node } as CatalogNode & { lastBuild?: { builtAt: string } | null };
	if (filled.status) return filled;
	const stale = filled.stale ?? [];
	const status: NodeBuildStatus =
		filled.kind === 'source'
			? 'source'
			: filled.lastOutcome === 'failed'
				? 'failed'
				: stale.some((r) => r.reason === 'changed')
					? 'changed'
					: stale.some((r) => r.reason === 'behind')
						? 'behind'
						: filled.lastBuild || filled.lastOutcome
							? 'current'
							: 'not_built';
	return { ...filled, status, statusAt: filled.lastBuild?.builtAt ?? null };
}

const TOPS = ['north', 'south', 'east', 'west', 'central', 'coastal'];
const SUBS = ['a', 'b', 'c', 'd'];
const LEAVES = ['p', 'q', 'r', 's'];
const PER_LEAF = 36;

/**
 * A project whose folders all wait on each other, for the work budget of Lineage's Expand all: six top-level
 * folders, each with four subfolders of four folders of 36 nodes, 3,456 in all. One chain visits every leaf
 * folder in turn at each step, so every folder waits on every other at every depth, both ways, and its layout
 * takes the compound path. Copies of `template`; deterministic.
 */
export function tangledProjectNodes(template: CatalogNode): CatalogNode[] {
	const leaves = SUBS.flatMap((s) => LEAVES.flatMap((l) => TOPS.map((t) => [t, s, l] as const)));
	const nodes: CatalogNode[] = [];
	let previous: string | null = null;
	for (let i = 0; i < PER_LEAF; i++)
		for (const [t, s, l] of leaves) {
			const key = `${t}_${s}${l}_${String(i).padStart(2, '0')}`;
			nodes.push({ ...template, key, group: `${t}/${s}/${l}`, path: `sql/models/${t}/${s}/${l}/${key}.sql`, upstream: previous ? [previous] : [], description: 'Orders by region' });
			previous = key;
		}
	return nodes;
}
