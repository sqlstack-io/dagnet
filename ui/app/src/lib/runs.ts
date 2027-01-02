// What the runs list reads of `dgn server`: its asset runs, a window at a time, and the change signals that say
// when to read again.
import { ApiError, responseError } from '@sqlstack/dagnet-ui/api-errors';
import { changeSequence } from '@sqlstack/dagnet-ui/change-channels';
import { visibleStream } from '@sqlstack/dagnet-ui/document-activity';
import { live } from '$lib/live.svelte';
import { outputLive, pageQuery, SEARCH_PARTS, toNodeOutputIndex, toNodeOutputPage, type NodeOutputAt, type OutputWire as Wire } from '@sqlstack/dagnet-ui/output-wire';
import type { NodeOutputMatches, NodeOutputSearch } from '@sqlstack/dagnet-ui/node-output';
import { RUN_WINDOW, fullWindow, queueEntriesOf, runPageQuery, runRowPageOver, toRun, toRunPage, toRuns, toUnreadableRuns, windowEnd, type RunListingWire, type RunPageWire, type RunWire } from '@sqlstack/dagnet-ui/run-wire';
import type { Run, Timeline } from '@sqlstack/dagnet-ui/runs';
import { timelineOf, type TimelineReads } from '@sqlstack/dagnet-ui/timeline';
import { person } from '$lib/person.svelte';
import { cancelRun } from '$lib/run-page';
import type { RunNode, RunRowQuery } from '@sqlstack/dagnet-ui/runs';

type Scope = { locationId: string; target: string };

export async function read<T>(path: string, signal?: AbortSignal): Promise<T> {
	return readAt(`/api/control${path}`, signal);
}

/** A read of any of the server's JSON routes, such as `/api/admin/...`, by its full path. */
export async function readAt<T>(url: string, signal?: AbortSignal): Promise<T> {
	const response = await fetch(url, { credentials: 'same-origin', headers: { accept: 'application/json' }, signal });
	if (response.status === 401) person.sessionEnded();
	if (!response.ok) throw await responseError(response);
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

export const runsClient = {
	async listRunRows(scope: Scope, query: RunRowQuery = {}) {
		const page = await read<RunPageWire>(`/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}/runs/page?${runPageQuery(query)}`);
		return toRunPage(page, scope.locationId, toRun);
	},
	/** The queue in claim order, each run with its position and what it waits on. */
	async listQueue(scope: Scope) {
		const query = new URLSearchParams({ queued: 'true', limit: String(RUN_WINDOW) });
		const listing = await read<RunListingWire>(`/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}/runs?${query}`);
		return queueEntriesOf(listing.runs, scope.locationId, toRun);
	},
	/** The timeline of a window: runs back to its start, at most ten windows, and the target's jobs, triggers and ticks since then. */
	async timeline(scope: Scope, span: { since: string; until: string }): Promise<Timeline> {
		const base = `/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}`;
		const runWindows = async () => {
			const held = [await window(scope, null)];
			for (let last = held[0]; held.length < 10 && fullWindow(last) && (windowEnd(last)?.queued_at ?? '') >= span.since; held.push(last)) {
				last = await window(scope, null, windowEnd(last));
			}
			return held;
		};
		const ticks = new URLSearchParams({ since: span.since, limit: '200' });
		const [held, jobs, triggers, tickRows] = await Promise.all([
			runWindows(),
			read<TimelineReads['jobs']>(`${base}/jobs`),
			read<TimelineReads['triggers']>(`${base}/triggers`),
			read<TimelineReads['ticks']>(`${base}/ticks?${ticks}`)
		]);
		const runs = toRuns(held.flatMap((w) => w.runs), scope.locationId, toRun);
		return { ...timelineOf({ runs, jobs, triggers, ticks: tickRows }, span, Date.now()), unreadable: toUnreadableRuns(held) };
	},
	cancelRun: (_scope: Scope, runId: string) => cancelRun(runId),
	/** Cancels each active run the query's newest window shows that no one asked to cancel yet. */
	async cancelMatchingRuns(scope: Scope, query: RunRowQuery): Promise<{ done: string[]; failed: { runId: string; error: string }[] }> {
		const { rows } = runRowPageOver<RunWire, ReturnType<typeof toRun>>([await window(scope, nodeOf(query))], scope.locationId, { ...query, cursor: null, limit: RUN_WINDOW }, toRun);
		const result: { done: string[]; failed: { runId: string; error: string }[] } = { done: [], failed: [] };
		for (const { run } of rows.filter((row) => ['queued', 'running'].includes(row.run.status) && !row.run.cancelRequestedAt)) {
			try {
				await cancelRun(run.id);
				result.done.push(run.id);
			} catch (error) {
				result.failed.push({ runId: run.id, error: error instanceof Error ? error.message : String(error) });
			}
		}
		return result;
	}
};

export type Change = {
	topic: string;
	checks?: import('@sqlstack/dagnet-ui/schema').components['schemas']['DecidedNode'][];
	version?: number;
	previous_version?: number;
	full?: boolean;
	delta?: RunPageWire & { order: string[]; members?: Record<string, string[]> };
};
type Handler = (channel: string, change?: Change) => void;

/** Each scope's one change feed and who listens to it: a browser opens six connections to a server at most, so reads share it. */
const feeds = new Map<string, { stop: () => void; handlers: Set<Handler>; view?: string }>();

/** Calls `handler` with each change channel the server reports for the scope; returns how to stop. */
export function watchChanges(scope: Scope, handler: Handler, view?: string): () => void {
	const key = `${scope.locationId}/${scope.target}`;
	let held = feeds.get(key);
	if (!held || (view !== undefined && held.view !== view)) {
		const handlers = held?.handlers ?? new Set<Handler>();
		held?.stop();
		const search = view ? `?${new URLSearchParams({ view })}` : '';
		const stop = visibleStream(() => {
			const feed = new EventSource(`/api/control/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}/changes${search}`, { withCredentials: true });
			let waiting = true;
			let sequence = changeSequence();
			let version: number | undefined;
			const receive = (event: Event) => {
				const message = event as MessageEvent<string>;
				const action = sequence(message.lastEventId);
				if (action === 'ignore') return;
				if (action === 'accept' && event.type === 'keepalive') return;
				const change: Change = action === 'reload' ? { topic: 'all' } : JSON.parse(message.data);
				if (change.topic === 'all') {
					waiting = false;
					version = undefined;
				} else if (change.topic?.startsWith('node_status:')) {
					if (change.version == null || change.previous_version == null ||
						(version !== undefined && change.previous_version !== version)) change.full = true;
					version = change.version;
				}
				if (change.topic) for (const h of [...handlers]) h(change.topic, change);
			};
			feed.addEventListener('changed', receive);
			feed.addEventListener('keepalive', receive);
			feed.onopen = () => {
				sequence = changeSequence();
				live.set(key, 'live');
			};
			feed.onerror = () => {
				live.set(key, feed.readyState === EventSource.CLOSED ? 'offline' : 'reconnecting');
				// The connection can open and fail before the initial `all` arrives.
				if (!waiting) return;
				waiting = false;
				for (const h of [...handlers]) h('all');
			};
			return () => {
				feed.close();
				live.set(key, 'connecting');
			};
		});
		held = { stop, handlers, view };
		feeds.set(key, held);
	}
	const own = held;
	// Each watch is its own entry, so the same handler watched twice stops once per stop.
	const entry: Handler = (...args) => handler(...args);
	own.handlers.add(entry);
	return () => {
		own.handlers.delete(entry);
		const current = feeds.get(key);
		if (!own.handlers.size && current?.handlers === own.handlers) {
			current.stop();
			feeds.delete(key);
		}
	};
}

/** A run's path under the scope's target. */
function runPath(scope: Scope, runId: string): string {
	return `/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}/runs/${encodeURIComponent(runId)}`;
}

function queryOf(values: Record<string, string | number | boolean | undefined>): string {
	return new URLSearchParams(Object.entries(values).flatMap(([k, v]) => (v === undefined ? [] : [[k, String(v)]]))).toString();
}

/** What a node's output page reads of the server's output store. */
export const outputClient = {
	supports: () => true,
	async getNodeOutputIndex(scope: Scope, runId: string, nodeKey: string) {
		const [index, nodes] = await Promise.all([
			read<Wire['RunOutputIndex']>(`${runPath(scope, runId)}/output/index?${queryOf({ node: nodeKey })}`),
			read<{ node_key: string; status: string }[]>(`${runPath(scope, runId)}/nodes`)
		]);
		return toNodeOutputIndex(index, nodeKey, outputLive(nodes.map((n) => ({ nodeKey: n.node_key, status: n.status as RunNode['status'] })), nodeKey));
	},
	async getNodeOutputPage(scope: Scope, runId: string, nodeKey: string, at: NodeOutputAt) {
		return toNodeOutputPage(await read<Wire['OutputPage']>(`${runPath(scope, runId)}/output/lines?${queryOf(pageQuery(nodeKey, at))}`));
	},
	async searchNodeOutput(scope: Scope, runId: string, nodeKey: string, query: string, from: number, direction: 'forward' | 'backward', signal?: AbortSignal): Promise<NodeOutputSearch> {
		// A large output is searched a bounded part at a time: carry on from where each part stopped, for a few parts,
		// then hand back where to search on. A newer search aborts this one.
		const searchFrom = (start: number) => read<Wire['OutputSearch']>(`${runPath(scope, runId)}/output/search?${queryOf({ node: nodeKey, text: query, from: start, direction })}`, signal);
		let found = await searchFrom(from);
		for (let part = 1; part < SEARCH_PARTS && found.line == null && found.continue_from != null; part++) found = await searchFrom(found.continue_from);
		return { line: found.line ?? null, count: found.count ?? null, rank: found.rank ?? null, continueFrom: found.line == null ? (found.continue_from ?? null) : null };
	},
	async countNodeOutputMatches(scope: Scope, runId: string, nodeKey: string, query: string, from: number, signal?: AbortSignal): Promise<NodeOutputMatches> {
		const data = await read<Wire['OutputMatches']>(`${runPath(scope, runId)}/output/matches?${queryOf({ node: nodeKey, text: query, from })}`, signal);
		return { count: data.count, continueFrom: data.continue_from ?? null };
	},
	nodeOutputDownloadUrl(scope: Scope, runId: string, nodeKey: string): string {
		return `/api/control${runPath(scope, runId)}/output/download?${queryOf({ node: nodeKey })}`;
	}
};

/** One node of a run, as the run's node list sends it. */
export type RunNodeWire = { node_key: string; status: string; started_at: string | null; ended_at: string | null; error_code: string | null; warning_count: number; skipped_because_of: string | null };

/** A run, its job runs, and each one's nodes; null for a run the server doesn't know. */
export async function readRun(scope: Scope, runId: string): Promise<{ run: Run; children: Run[]; nodes: (RunNodeWire & { runId: string })[] } | null> {
	let family: { runs: RunWire[] };
	try {
		family = await read(`${runPath(scope, runId)}/family`);
	} catch (error) {
		if (error instanceof ApiError && error.status === 404) return null;
		throw error;
	}
	const runs = family.runs.map((r) => toRun(r, scope.locationId, family.runs.filter((c) => c.parent_run_id === r.run_id).length));
	const run = runs.find((r) => r.id === runId);
	if (!run) return null;
	const children = runs.filter((r) => r.parentRunId === runId);
	const nodes = await Promise.all([run, ...children].map(async (r) => (await read<RunNodeWire[]>(`${runPath(scope, r.id)}/nodes`)).map((n) => ({ ...n, runId: r.id }))));
	return { run, children, nodes: nodes.flat() };
}
