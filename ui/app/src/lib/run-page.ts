// What the shared run page (@sqlstack/dagnet-ui/run-page) reads of `dgn server`: a run with its job runs and nodes, its
// lineage, its events and output as they arrive, and its nodes' errors; and its changes: cancel, rerun, and cancel or
// retry a job of a group run.
import { responseError } from '@sqlstack/dagnet-ui/api-errors';
import { csrfToken } from '@sqlstack/dagnet-ui/shell/session';
import type { MemberRetryScope } from '@sqlstack/dagnet-ui/runs';
import type { QueueEntry } from '@sqlstack/dagnet-ui/queue';
import type { RunPageClient, RunPageDetail } from '@sqlstack/dagnet-ui/run-page/host';
import type { FollowedPart, FollowedRun } from '@sqlstack/dagnet-ui/run-page/state.svelte';
import type { DetailsProvenance } from '@sqlstack/dagnet-ui/run-drawers/details-drawer';
import type { LogEvent } from '@sqlstack/dagnet-ui/run-pane/log';
import type { components } from '@sqlstack/dagnet-ui/schema';
import type { RunNodeStatus } from '@sqlstack/dagnet-ui/node-status';
import { formatBytes, plural } from '@sqlstack/ui-kit/counts';
import type { GroupRootFailure, Run, RunEdge, RunEventPhase, RunNode, RunOutputLine } from '@sqlstack/dagnet-ui/runs';
import { person } from '$lib/person.svelte';
import { place } from '$lib/place.svelte';
import { read, readRun, watchChanges } from '$lib/runs';

type Wire = components['schemas'];
type Scope = { locationId: string };

/** One of a run's events, as the page's log reads it. */
export type DagEvent = LogEvent & {
	message: string | null;
	result?: Wire['AssetRunFollow']['events'][number];
	lease?: string;
	outcome: string | null;
	producer: string | null;
	/** A preparation step the run process reported, such as fetching the snapshot, with how long it took once finished. */
	phase?: RunEventPhase | null;
};

/** DagNet's preparation step events under the names the shared run log and preparation read. */
const STEP_EVENTS: Record<string, string> = { step_started: 'invocation_phase_started', step_finished: 'invocation_phase' };

/** A run as its page shows it, with what the Details panel and the banners read. */
export type DagDetail = RunPageDetail<Run, RunNode> & {
	rootFailures: GroupRootFailure[];
	parent: Run | null;
	rerunOf: Run | null;
	reruns: Run[];
	provenance: DetailsProvenance | null;
	selection: string[];
};

/** The target under the location the page reads: `dgn server` serves one per location. */
function runPath(scope: Scope, runId: string): string {
	const target = place.scope?.locationId === scope.locationId ? place.scope.target : '';
	return `/locations/${scope.locationId}/targets/${encodeURIComponent(target)}/runs/${encodeURIComponent(runId)}`;
}

export async function post<T>(path: string, body: unknown): Promise<T> {
	const response = await fetch(`/api/control${path}`, {
		method: 'POST',
		credentials: 'same-origin',
		headers: { accept: 'application/json', 'content-type': 'application/json', 'x-dgn-csrf': csrfToken(document.cookie, '__Host-dgn-csrf') },
		body: JSON.stringify(body)
	});
	if (response.status === 401) person.sessionEnded();
	if (!response.ok) throw await responseError(response);
	return (await response.json()) as T;
}

/** Asks the server to stop run `runId`. */
export function cancelRun(runId: string): Promise<{ applied: boolean }> {
	return post('/runs/cancel', { run_id: runId, event_id: crypto.randomUUID(), reason: 'Cancelled from the web UI' });
}

function toNode(wire: Wire['AssetNodeRecord'], run: Run): RunNode {
	return {
		nodeKey: wire.node_key,
		kind: wire.node_key.split(':')[0] || null,
		runId: run.id,
		jobKey: run.jobKey,
		status: wire.status as RunNodeStatus,
		attempt: 1,
		startedAt: wire.started_at ?? null,
		endedAt: wire.ended_at ?? null,
		errorCode: wire.error_code ?? null,
		errorMessage: null,
		errorLocation: null,
		errorDetail: null,
		skippedBecauseOf: wire.skipped_because_of ? { nodeKey: wire.skipped_because_of, runId: run.id, jobKey: run.jobKey } : null,
		warningCount: wire.warning_count ?? 0
	};
}

async function readDetail(scope: Scope, runId: string): Promise<DagDetail | null> {
	const target = place.scope?.target;
	if (!target) return null;
	const found = await readRun({ locationId: scope.locationId, target }, runId);
	if (!found) return null;
	const byId = new Map([found.run, ...found.children].map((r) => [r.id, r]));
	const roots = found.children.length ? await read<Wire['JobGroupRootFailure'][]>(`${runPath(scope, runId)}/root-failures`) : [];
	return {
		run: found.run,
		children: found.children,
		nodes: found.nodes.map((n) => toNode(n as Wire['AssetNodeRecord'], byId.get(n.runId)!)),
		cancel: null,
		waits: [],
		rootFailures: roots.map((r) => ({
			jobKey: r.job_key,
			nodeKey: r.node_key ?? null,
			blockedJobs: r.blocked_jobs,
			blockedNodes: r.blocked_nodes,
			blockedNodeCount: r.blocked_node_count
		})),
		parent: null,
		rerunOf: null,
		reruns: [],
		provenance: null,
		selection: []
	};
}

/** What the page held of one run's events and output, and where the next read starts. */
type Held = {
	events: DagEvent[];
	lines: (RunOutputLine & { runId: string })[];
	eventsAfter: number;
	outputFrom: number;
	ended: boolean;
	reading: Promise<unknown>;
};

/** Reads each run's events and output on from where the last read stopped; a run read once after it ended isn't read again. */
export function follower() {
	const held = new Map<string, Held>();
	return async (scope: Scope, id: string, ended: boolean): Promise<FollowedRun<DagEvent>> => {
		const key = `${scope.locationId}|${id}`;
		const h =
			held.get(key) ??
			held
				.set(key, {
					events: [],
					lines: [],
					eventsAfter: 0,
					outputFrom: 1,
					ended: false,
					reading: Promise.resolve()
				})
				.get(key)!;
		// One read of a run at a time, each starting where the last stopped, so overlapping reads add nothing twice.
		const read_ = h.reading.then(() => readOn(scope, id, ended, h));
		h.reading = read_.catch(() => {});
		const failed = await read_;
		return { id, events: h.events, lines: h.lines, logs: [], failed };
	};
}

/** The most events and output rows one follow read returns, the server's caps. */
const EVENTS_LIMIT = 5000;
const OUTPUT_LIMIT = 2000;

/**
 * Reads run `id` on from where `h` stopped, page after page until the server has nothing more, then holds it once the
 * run had ended. Returns the parts the server couldn't give, such as its output: the events still came, and the run is
 * read again, from where its output stopped, until they do.
 */
async function readOn(scope: Scope, id: string, ended: boolean, h: Held): Promise<FollowedPart[]> {
	if (h.ended) return [];
	const failed: FollowedPart[] = [];
	let more = true;
	while (more) {
		const query = new URLSearchParams({ events_after: String(h.eventsAfter), events_limit: String(EVENTS_LIMIT), output: 'true', output_from: String(h.outputFrom), output_limit: String(OUTPUT_LIMIT) });
		const page = await read<Wire['AssetRunFollow']>(`${runPath(scope, id)}/follow?${query}`);
		const eventsBefore = h.eventsAfter;
		for (const e of page.events) {
			if (e.storage_id <= h.eventsAfter) continue;
			const phase = e.step ? { phase: e.step, durationMs: e.duration_ms ?? null, count: null, name: null, detail: null } : null;
			const message = e.reason === 'memory_limit_exceeded' && e.used_bytes && e.leased_bytes
				? `Memory limit reached. Used ${formatBytes(e.used_bytes)}; allowed ${formatBytes(e.leased_bytes)}.`
				: e.message ?? null;
			const lease = e.lease_id && e.unit_id ? [
				e.amount_microunits && (e.unit_id === 'cpu' ? plural(e.amount_microunits / 1_000_000, 'CPU') : `${e.amount_microunits / 1_000_000} × ${e.unit_id}`),
				e.memory_bytes && `${formatBytes(e.memory_bytes)} memory`
			].filter(Boolean).join(', ') : undefined;
			h.events.push({ id: e.event_id, runId: id, type: STEP_EVENTS[e.event_type] ?? e.event_type, occurredAt: e.occurred_at, nodeKey: e.node_key ?? null, message, lease, outcome: e.outcome ?? null, producer: e.producer ?? null, phase, result: e.event_type === 'node_result' ? e : undefined });
			h.eventsAfter = Math.max(h.eventsAfter, e.storage_id);
		}
		more = page.events.length >= EVENTS_LIMIT && h.eventsAfter > eventsBefore;
		const outputBefore = h.outputFrom;
		if (page.output.state === 'read') {
			for (const row of page.output.page.rows) {
				if (row.kind !== 'line') continue;
				const line = row.line;
				if (line.number < h.outputFrom) continue;
				h.lines.push({ runId: id, invocationId: id, stream: line.stream, at: line.at, text: line.text, error: false, nodeKey: line.node_key === 'run' ? null : line.node_key });
				h.outputFrom = Math.max(h.outputFrom, line.number + 1);
			}
			const next = page.output.page.next;
			if (next != null && next > h.outputFrom) h.outputFrom = next;
			// Only a page that moved the cursor on can have one after it.
			more ||= next != null && h.outputFrom > outputBefore;
		} else if (page.output.state === 'failed' && !failed.length) failed.push({ part: 'output', message: page.output.reason });
	}
	h.events = [...h.events];
	h.lines = [...h.lines];
	// A run that had ended when this read began can't change: once read to its end, it isn't read again.
	h.ended = ended && !failed.length;
	return failed;
}

/** The run page's calls on `dgn server`. */
export const runPageClient: RunPageClient<DagDetail> = {
	getRunDetail: readDetail,
	async getRunEdges(scope, runId): Promise<RunEdge[]> {
		return (await read<{ from: string; to: string }[]>(`${runPath(scope, runId)}/edges`)).map((e) => ({ from: e.from, to: e.to }));
	},
	async getRunFamily(scope, runId) {
		const detail = await readDetail(scope, runId);
		return detail && { run: detail.run, children: detail.children };
	},
	async listPublications() {
		return [];
	},
	async listQueue(): Promise<QueueEntry<Run>[]> {
		return [];
	},
	async getRunNodeErrors(scope, nodes) {
		const target = place.scope?.target ?? '';
		const reads = await post<Wire['RunNodeErrorRead'][]>(`/locations/${scope.locationId}/targets/${encodeURIComponent(target)}/node-errors`, {
			nodes: nodes.map((n) => ({ run_id: n.runId, node_key: n.nodeKey }))
		});
		return reads.map((r) => ({
			runId: r.run_id,
			nodeKey: r.node_key,
			refusal: r.refusal ?? null,
			error: r.error
				? {
						nodeKey: r.node_key,
						errorCode: r.error.error_code ?? null,
						message: r.error.message ?? null,
						file: r.error.path ?? null,
						warnings: r.error.warnings ?? []
					}
				: null
		}));
	},
	cancelRun: (_scope, runId) => cancelRun(runId),
	async cancelGroupMember(_scope, groupRunId, jobKey, force) {
		const reason = force ? 'Force cancelled from the web UI' : 'Cancelled from the web UI';
		await post('/runs/cancel-member', { event_id: crypto.randomUUID(), job_group_run_id: groupRunId, job_key: jobKey, reason, force });
	},
	async retryGroupMember(_scope, groupRunId, jobKey, retry: MemberRetryScope) {
		const runId = crypto.randomUUID();
		await post('/runs/retry-member', { run_id: runId, job_group_run_id: groupRunId, job_key: jobKey, scope: retry, reason: 'Retried from the web UI' });
		return runId;
	},
	async rerunRun(_scope, sourceRunId, fromFailure) {
		const runId = crypto.randomUUID();
		await post('/runs/rerun', { run_id: runId, source_run_id: sourceRunId, from_failure: fromFailure, priority: 0, reason: 'Rerun from the web UI' });
		return runId;
	},
	supports: (method) => method !== 'listQueue',
	changes: {
		subscribe(handler) {
			const scope = place.scope;
			return scope ? watchChanges(scope, (channel) => handler({ channel })) : () => {};
		}
	}
};
