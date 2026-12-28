// What a node's page reads of `dgn server` beyond the catalog: the runs that built it, the error of its newest
// failure, and the checks on it, as the shared node page shows them.
import { ApiError } from '@sqlstack/dagnet-ui/api-errors';
import { nodeStatusLabel, nodeStatusTone, type RunNodeStatus } from '@sqlstack/dagnet-ui/node-status';
import type { NodeCheck, NodeRun } from '@sqlstack/dagnet-ui/node-page/types';
import { shortRunId } from '@sqlstack/dagnet-ui/run-id';
import type { components } from '@sqlstack/dagnet-ui/schema';
import { to } from '$lib/app';
import type { AssetCheck } from '$lib/checks';
import { post } from '$lib/run-page';
import { read } from '$lib/runs';
import { place } from '$lib/place.svelte';
import { namedNode } from '$lib/snapshots';

type Wire = components['schemas'];
type Scope = { locationId: string; target: string };

/** A build of the node with the run it was in. */
export type AssetNodeRun = NodeRun & { runId: string; finished: RunNodeStatus | null };

/** How many recent runs the node page lists. */
const RUNS = 50;

const base = (scope: Scope) => `/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}`;

const FINISHED = new Set<string>(['success', 'warn', 'failed', 'skipped']);

function durationOf(r: Wire['NodeRunRecord']): number | null {
	if (!r.started_at || !r.ended_at) return null;
	return Math.max(0, Date.parse(r.ended_at) - Date.parse(r.started_at));
}

/** The node's runs, newest first. */
export async function readNodeRuns(scope: Scope, key: string): Promise<AssetNodeRun[]> {
	const runs = place.snapshot ? (await namedNode(scope, place.snapshot.name, key)).runs : await read<Wire['NodeRunRecord'][]>(`${base(scope)}/nodes/${encodeURIComponent(key)}/runs?limit=${RUNS}`);
	return runs.map((r) => {
		const status = r.status as RunNodeStatus;
		return {
			key: r.run_id,
			runId: r.run_id,
			finished: FINISHED.has(r.status) ? status : null,
			status: { label: nodeStatusLabel[status] ?? r.status, tone: nodeStatusTone[status] ?? 'var(--sb-text-faint)' },
			failed: r.status === 'failed',
			message: r.error_code ?? (r.skipped_because_of ? `Skipped because ${r.skipped_because_of} did not succeed` : null),
			run: { href: to(`/runs/${r.run_id}`), label: shortRunId(r.run_id) },
			noRun: null,
			jobKey: r.job_key ?? null,
			rows: r.table_rows ?? r.rows_affected ?? null,
			durationMs: durationOf(r),
			startedAt: r.started_at ?? r.queued_at
		};
	});
}

/** Why the node's newest failure failed; null when the server has no error or the person may not see it. */
export async function readNodeError(scope: Scope, runId: string, key: string): Promise<{ code: string | null; message: string | null; path: string | null } | null> {
	try {
		const [found] = await post<Wire['RunNodeErrorRead'][]>(`${base(scope)}/node-errors`, { nodes: [{ run_id: runId, node_key: key }] });
		return found?.error ? { code: found.error.error_code ?? null, message: found.error.message ?? null, path: found.error.path ?? null } : null;
	} catch (e) {
		// Errors can hold data, so a person without `view.evidence` sees the outcome without them.
		if (e instanceof ApiError && e.status === 403) return null;
		throw e;
	}
}

/** A node's source as its snapshot published it: its file, the lines it spans and their text. */
export type NodeCode = Wire['NodeCode'];

/** The node's own lines in its file; null when the snapshot published none, as before sources were published. */
export async function readNodeCode(scope: Scope, key: string): Promise<NodeCode | null> {
	try {
		if (place.snapshot) return (await namedNode(scope, place.snapshot.name, key)).code ?? null;
		return await read<NodeCode>(`${base(scope)}/nodes/${encodeURIComponent(key)}/code`);
	} catch (e) {
		if (e instanceof ApiError && e.status === 404) return null;
		throw e;
	}
}

/** The checks that read `key`, as the node page lists them. */
export function nodeChecks(checks: readonly AssetCheck[], key: string): NodeCheck[] {
	return checks
		.filter((c) => c.reads.includes(key))
		.map((c) => ({
			key: c.id,
			name: c.name,
			column: null,
			outcome: c.latest?.outcome ?? null,
			severity: null,
			scope: null,
			mode: null,
			result: '',
			checkedAt: c.latest?.evaluatedAt || null,
			href: to(`/checks/${encodeURIComponent(c.id)}`)
		}));
}
