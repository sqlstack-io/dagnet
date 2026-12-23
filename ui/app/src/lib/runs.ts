// What the runs list reads of `dgn server`: its asset runs, a window at a time, and the change signals that say
// when to read again.
import { ApiError } from '@sqlstack/dagnet-ui/api-errors';
import { RUN_WINDOW, runRowPageOver, runTabCountsOf, toRun, windowEnd, type RunListingWire, type RunRowPage, type RunWire } from '@sqlstack/dagnet-ui/run-wire';
import type { RunRowQuery, RunTabCounts } from '@sqlstack/dagnet-ui/runs';

type Scope = { locationId: string; target: string };

/** The windows of runs read so far for one scope and node filter, newest first. */
const windows = new Map<string, RunListingWire[]>();

async function read<T>(path: string): Promise<T> {
	const response = await fetch(`/api/control${path}`, { credentials: 'same-origin', headers: { accept: 'application/json' } });
	if (!response.ok) throw new ApiError((await response.text()) || response.statusText, response.status);
	return (await response.json()) as T;
}

/** The node a query's filter names, which the server filters on; the rest the page filters itself. */
function nodeOf(query: RunRowQuery): string | null {
	const [node, ...others] = query.filter?.nodeKeys ?? [];
	if (others.length) throw new ApiError('Filter runs by one node at a time', 400);
	return node ?? null;
}

async function window(scope: Scope, node: string | null, after?: { queued_at: string; run_id: string }): Promise<RunListingWire> {
	const query = new URLSearchParams({ limit: String(RUN_WINDOW) });
	if (node) query.set('node', node);
	if (after) {
		query.set('before_queued_at', after.queued_at);
		query.set('before_run_id', after.run_id);
	}
	return read(`/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}/runs?${query}`);
}

/** The newest window, read again, then as many older ones as the cursor has loaded. */
async function loaded(scope: Scope, query: RunRowQuery): Promise<RunListingWire[]> {
	const node = nodeOf(query);
	const key = `${scope.locationId}/${scope.target}/${node ?? ''}`;
	const older = Number((query.cursor ?? '').split('+')[1]) || 0;
	const held = [await window(scope, node), ...(windows.get(key)?.slice(1) ?? [])];
	while (held.length <= older) {
		const end = windowEnd(held[held.length - 1]);
		if (!end) break;
		held.push(await window(scope, node, end));
	}
	windows.set(key, held);
	return held;
}

export const runsClient = {
	async listRunRows(scope: Scope, query: RunRowQuery = {}): Promise<RunRowPage> {
		return runRowPageOver<RunWire, ReturnType<typeof toRun>>(await loaded(scope, query), scope.locationId, query, toRun);
	},
	async runTabCounts(scope: Scope, query: RunRowQuery = {}): Promise<RunTabCounts> {
		return runTabCountsOf((await window(scope, nodeOf(query))).runs, scope.locationId, query);
	},
	cancelRun(): Promise<unknown> {
		return Promise.reject(new ApiError('dgn server cannot change runs yet', 400));
	},
	cancelMatchingRuns(): Promise<{ done: string[]; failed: { runId: string; error: string }[] }> {
		return Promise.reject(new ApiError('dgn server cannot change runs yet', 400));
	}
};

/** Calls `handler` with each change channel the server reports for the scope; returns how to stop. */
export function watchChanges(scope: Scope, handler: (channel: string) => void): () => void {
	const feed = new EventSource(`/api/control/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}/changes`, { withCredentials: true });
	feed.addEventListener('changed', (event) => {
		const topic = (JSON.parse((event as MessageEvent<string>).data) as { topic?: string }).topic;
		if (topic) handler(topic);
	});
	return () => feed.close();
}
