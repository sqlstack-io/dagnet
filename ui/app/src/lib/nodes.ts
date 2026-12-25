// What the Nodes pages read of `dgn server`: the current snapshot's assets and checks, each one's newest outcome,
// and a node's recent runs and the error of its newest failure.
import { ApiError } from '@sqlstack/dagnet-ui/api-errors';
import type { components } from '@sqlstack/dagnet-ui/schema';
import { post } from '$lib/run-page';
import { read } from '$lib/runs';

type Wire = components['schemas'];
type Scope = { locationId: string; target: string };

/** A node's newest outcome; `never` until a run builds it. */
export type NodeOutcome = 'success' | 'failed' | 'never';

export type CatalogNode = {
	key: string;
	kind: string;
	name: string;
	tags: string[];
	dependsOn: string[];
	outcome: NodeOutcome;
	runId: string | null;
	endedAt: string | null;
};

export type NodeRun = { runId: string; jobKey: string | null; status: string; queuedAt: string; endedAt: string | null; errorCode: string | null; skippedBecauseOf: string | null };

export type NodePage = {
	node: CatalogNode;
	/** The nodes it reads and the nodes that read it, as the catalog lists them. */
	upstream: CatalogNode[];
	downstream: CatalogNode[];
	runs: NodeRun[];
	/** Why its newest outcome failed, when it did and the server still has the error. */
	error: { code: string | null; message: string | null; path: string | null } | null;
};

/** How many recent runs the node page lists. */
const RUNS = 50;

const base = (scope: Scope) => `/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}`;

/** `asset:orders` as `orders`. */
const nameOf = (key: string) => key.slice(key.indexOf(':') + 1);

export async function listNodes(scope: Scope): Promise<CatalogNode[]> {
	const [nodes, states] = await Promise.all([
		read<Wire['AssetNode'][]>(`${base(scope)}/nodes`),
		read<{ states: Record<string, Wire['AssetNodeState']> }>(`${base(scope)}/node-states`)
	]);
	return nodes
		.map((n) => {
			const state = states.states[n.key];
			return {
				key: n.key,
				kind: n.key.slice(0, n.key.indexOf(':')),
				name: nameOf(n.key),
				tags: n.tags,
				dependsOn: n.depends_on,
				outcome: state ? (state.status === 'success' ? 'success' : 'failed') : 'never',
				runId: state?.run_id ?? null,
				endedAt: state?.ended_at ?? null
			} satisfies CatalogNode;
		})
		.sort((a, b) => a.name.localeCompare(b.name) || a.kind.localeCompare(b.kind));
}

/** One node with its neighbours, recent runs and newest error; null when the current snapshot has no such node. */
export async function readNode(scope: Scope, key: string): Promise<NodePage | null> {
	const [nodes, runs] = await Promise.all([
		listNodes(scope),
		read<Wire['NodeRunRecord'][]>(`${base(scope)}/nodes/${encodeURIComponent(key)}/runs?limit=${RUNS}`)
	]);
	const node = nodes.find((n) => n.key === key);
	if (!node) return null;
	const byKey = new Map(nodes.map((n) => [n.key, n]));
	let error: NodePage['error'] = null;
	if (node.outcome === 'failed' && node.runId) {
		try {
			const [found] = await post<Wire['RunNodeErrorRead'][]>(`${base(scope)}/node-errors`, { nodes: [{ run_id: node.runId, node_key: key }] });
			if (found?.error) error = { code: found.error.error_code ?? null, message: found.error.message ?? null, path: found.error.path ?? null };
		} catch (e) {
			// Errors can hold data, so a person without `view.evidence` sees the outcome without them.
			if (!(e instanceof ApiError && e.status === 403)) throw e;
		}
	}
	return {
		node,
		upstream: node.dependsOn.flatMap((k) => byKey.get(k) ?? []),
		downstream: nodes.filter((n) => n.dependsOn.includes(key)),
		runs: runs.map((r) => ({ runId: r.run_id, jobKey: r.job_key ?? null, status: r.status, queuedAt: r.queued_at, endedAt: r.ended_at ?? null, errorCode: r.error_code ?? null, skippedBecauseOf: r.skipped_because_of ?? null })),
		error
	};
}

export const outcomeTone: Record<NodeOutcome, string> = { success: 'var(--sb-success)', failed: 'var(--sb-error)', never: 'var(--sb-text-faint)' };
export const outcomeLabel: Record<NodeOutcome, string> = { success: 'Built', failed: 'Failed', never: 'Not built yet' };
