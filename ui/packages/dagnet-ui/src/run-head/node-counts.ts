// A run's nodes by state, and the log filters its counts apply, for the line under its title. Pure.

import type { RunNodeStatus } from '../node-status';
import type { Run } from '../runs';
import type { QueuedJob } from '../run-tree/members';
import type { RowState } from '../run-tree/run-tree';

/** What the counts read of a run's page: its nodes, its group's jobs, and the filters each count applies. */
export type CountsView = {
	readonly countedNodes: readonly { status: RunNodeStatus }[];
	readonly detail: { children: readonly Run[] } | null | undefined;
	readonly queued: ReadonlyMap<string, QueuedJob> | null;
	readonly active: boolean;
	treeFilter: RowState | null;
	jobFilter: string | null;
	logHolds(text: string): boolean;
	toggleLog(text: string): void;
};

/** A quick filter of the run's log: what it writes into the filter, and what it shows. */
export type CountFilter = { text: string; label: string };

/** The log filters the node counts apply, by count. */
export const COUNT_FILTERS = {
	failed: { text: 'kind:node outcome:failed', label: 'failed nodes' },
	built: { text: 'outcome:built', label: 'built' },
	skipped: { text: 'outcome:skipped', label: 'skipped' },
	notRun: { text: 'kind:node outcome:not-run,cancelled', label: 'not run' },
	running: { text: 'outcome:building', label: 'building' },
	waiting: { text: 'outcome:waiting', label: 'waiting' },
	warnings: { text: 'level:warn', label: 'warnings' }
} satisfies Record<string, CountFilter>;

/** A run's nodes by state, for the line under its title. A node still pending counts as waiting while the run goes and as not run after. */
export type NodeCounts = { built: number; failed: number; warned: number; skipped: number; notRun: number; running: number; waiting: number };

export function nodeCounts(nodes: readonly { status: RunNodeStatus }[], active: boolean): NodeCounts {
	// One pass over the nodes: a large live run reads this on every update.
	const c: NodeCounts = { built: 0, failed: 0, warned: 0, skipped: 0, notRun: 0, running: 0, waiting: 0 };
	for (const { status: s } of nodes) {
		if (s === 'success' || s === 'warn') {
			c.built++;
			if (s === 'warn') c.warned++;
		} else if (s === 'failed') c.failed++;
		else if (s === 'skipped') c.skipped++;
		else if (s === 'not_run' || s === 'cancelled') c.notRun++;
		else if (s === 'running') c.running++;
		else if (s === 'pending') {
			if (active) c.waiting++;
			else c.notRun++;
		}
	}
	return c;
}
