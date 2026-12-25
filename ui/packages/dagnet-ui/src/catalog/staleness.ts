// Which built nodes are out of date, worked out from a server's node list and latest states: a node whose
// definition differs from the one its last build ran is changed, and a node an upstream was built after is behind.
import type { NodeBuildStatus, StaleReason } from './types';

/** A node as the server lists it: its key, its upstream keys and its definition's fingerprint in the served snapshot. */
export type StaleNode = { key: string; depends_on: readonly string[]; definition_hash?: string | null };
/** A node's latest success or failure: when it ended and the fingerprint its run built. */
export type StaleState = { status: string; ended_at?: string | null; definition_hash?: string | null };

const BUILT = new Set(['success', 'warn']);

/** Each built node's reasons to rebuild, empty when it is current; a node without a successful build has none. */
export function staleReasons(nodes: readonly StaleNode[], states: Readonly<Record<string, StaleState>>): Map<string, StaleReason[]> {
	const reasons = new Map<string, StaleReason[]>();
	for (const node of nodes) {
		const state = states[node.key];
		if (!state || !BUILT.has(state.status) || !state.ended_at) continue;
		const since = state.ended_at;
		const held: StaleReason[] = [];
		if (state.definition_hash && node.definition_hash && state.definition_hash !== node.definition_hash) {
			held.push({ reason: 'changed', change: 'definition', detail: 'The definition changed since it was last built here.', since });
		}
		const newer = node.depends_on.filter((key) => {
			const upstream = states[key];
			return upstream && BUILT.has(upstream.status) && upstream.ended_at && Date.parse(upstream.ended_at) > Date.parse(since);
		});
		if (newer.length) held.push({ reason: 'behind', upstream: newer, detail: 'Upstream nodes were built after its last build.', since });
		reasons.set(node.key, held);
	}
	return reasons;
}

/** A built node's status from its reasons: changed outranks behind. */
export function staleStatus(reasons: readonly StaleReason[]): Extract<NodeBuildStatus, 'current' | 'changed' | 'behind'> {
	if (reasons.some((r) => r.reason === 'changed')) return 'changed';
	return reasons.some((r) => r.reason === 'behind') ? 'behind' : 'current';
}
