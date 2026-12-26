// What a rerun of nodes picked on a run's page reruns: the choices its menu offers, and what in the run is
// downstream of them. Pure.

import type { RunNodeStatus } from '@sqlstack/dagnet-ui/node-status';
import { isUnfinishedNode } from '../runs';

/** The run's nodes downstream of `seeds` along `edges`, the seeds left out; `inRun` holds the run's nodes. */
export function downstreamInRun(seeds: readonly string[], edges: readonly { from: string; to: string }[], inRun: ReadonlySet<string>): string[] {
	const next = new Map<string, string[]>();
	for (const e of edges) {
		const known = next.get(e.from);
		if (known) known.push(e.to);
		else next.set(e.from, [e.to]);
	}
	const seen = new Set(seeds);
	const queue = [...seeds];
	const found: string[] = [];
	for (let key = queue.pop(); key !== undefined; key = queue.pop()) {
		for (const to of next.get(key) ?? []) {
			if (seen.has(to)) continue;
			seen.add(to);
			queue.push(to);
			if (inRun.has(to)) found.push(to);
		}
	}
	return found.sort();
}

/**
 * A rerun of nodes picked on a run's page. From failure: what didn't succeed among them and the run's nodes downstream
 * of it, which reruns some that built fine. From selected: the nodes and their downstream, whatever their state.
 * Selected only: just the nodes. `from` are the nodes the new run selects; `nodes` every node it reruns.
 */
export type NodeRerunChoice = {
	key: 'from_failure' | 'from_selected' | 'selected_only';
	label: string;
	/** What the choice includes, as the menu's lines under its label: which nodes, then how many of them already succeeded. */
	detail: [string, string];
	from: string[];
	downstream: boolean;
	nodes: string[];
	succeeded: number;
	/** The jobs the rerun reaches besides those of the picked nodes, in a group run; empty otherwise. */
	otherJobs: string[];
};

/** The choices for `picked` within a run's `nodes`; a choice that would rerun nothing is left out. */
export function nodeRerunChoices(picked: readonly string[], nodes: readonly { nodeKey: string; status: RunNodeStatus; jobKey?: string | null }[], edges: readonly { from: string; to: string }[]): NodeRerunChoice[] {
	const status = new Map(nodes.map((n) => [n.nodeKey, n.status]));
	const jobOf = new Map(nodes.map((n) => [n.nodeKey, n.jobKey ?? null]));
	const inRun = new Set(status.keys());
	const make = (key: NodeRerunChoice['key'], label: string, from: string[], downstream: boolean): NodeRerunChoice => {
		const all = [...new Set([...from, ...(downstream ? downstreamInRun(from, edges, inRun) : [])])].sort();
		const succeeded = all.filter((k) => status.get(k) === 'success' || status.get(k) === 'warn').length;
		const pickedJobs = new Set(from.map((k) => jobOf.get(k)));
		const otherJobs = [...new Set(all.map((k) => jobOf.get(k)).filter((j): j is string => !!j && !pickedJobs.has(j)))].sort();
		const done = succeeded ? `${succeeded} already succeeded` : 'none already succeeded';
		const detail: [string, string] = key === 'from_failure' ? ["What didn't succeed, plus downstream", done] : key === 'from_selected' ? ['All selected, plus downstream', done] : ['Only the selected nodes', `${done} · downstream not updated`];
		return { key, label, detail, from, downstream, nodes: all, succeeded, otherJobs };
	};
	const picks = [...new Set(picked)].filter((k) => inRun.has(k)).sort();
	if (!picks.length) return [];
	// Only what ended without succeeding starts From failure: a running or waiting node is still under way.
	const failed = picks.filter((k) => isUnfinishedNode(status.get(k)!));
	return [...(failed.length ? [make('from_failure', 'From failure', failed, true)] : []), make('from_selected', 'From selected', picks, true), make('selected_only', 'Selected only', picks, false)];
}
