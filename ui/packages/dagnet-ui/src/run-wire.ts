// What every server's run listing says of a run, as the runs list and run pages read it: the server's records
// to `Run`s, a page of rows over the windows read so far, and the tab counts. A product's own run record adds
// fields; its app maps those on top of `toRun`.
import type { Principal } from '@sqlstack/dagnet-ui/principal';
import { isActiveRun, type RunStatus } from '@sqlstack/dagnet-ui/run-status';
import type { QueueEntry, QueueWait } from '@sqlstack/dagnet-ui/queue';
import { UNFINISHED_NODE_STATUSES, type NodeCounts, type Run, type RunKind, type RunOrigin, type RunRow, type RunRowQuery, type RunTabCounts, type UnreadableRun } from '@sqlstack/dagnet-ui/runs';

/** How many runs one listing read asks for: a window, newest first. */
export const RUN_WINDOW = 1000;

/** The facts of a run every server's listing sends, as it writes them. */
export type RunWire = {
	run_id: string;
	target: string;
	snapshot_id: string;
	snapshot_generation?: number | null;
	snapshot_name?: string | null;
	name_generation?: number | null;
	queued_generation?: number | null;
	skipped_versions?: { generation: number; job_key?: string; reason_code: string; message: string }[];
	git_branch?: string | null;
	git_dirty?: boolean | null;
	git_revision?: string | null;
	job_key?: string | null;
	kind: RunKind;
	origin: RunOrigin;
	parent_run_id?: string | null;
	root_run_id: string;
	trigger_id?: string | null;
	trigger_name?: string | null;
	tick_id?: string | null;
	rerun_of_run_id?: string | null;
	requested_by: string;
	requester_name?: string | null;
	priority: number;
	status: RunStatus;
	status_reason?: string | null;
	queued_at: string;
	launched_at?: string | null;
	started_at?: string | null;
	ended_at?: string | null;
	cancel_requested_at?: string | null;
	cancelled_by?: string | null;
	canceller_name?: string | null;
	cancel_reason?: string | null;
	cancel_forced?: boolean;
	last_heartbeat_at?: string | null;
	last_event_storage_id?: number;
	node_counts_json: Record<string, number>;
	waiting_for?: { node_key: string; run_id?: string | null; job_key?: string | null; kind?: 'capacity_busy' | null; requested_at?: string | null }[];
	not_waited_for?: { job_key: string; run_id?: string | null; status?: RunStatus | null }[];
	/** Sent by a listing of the queue: the run's place in claim order and what holds it back. */
	queue?: { position: number; waits: QueueWaitWire[] } | null;
};

/** Why the scheduler can't claim a queued run yet, as the server writes it. */
export type QueueWaitWire =
	| { kind: 'job_concurrency_limit_full'; job_concurrency_limit: string; holders: string[] }
	| { kind: 'earlier_run'; run_id?: string | null; job_concurrency_limit: string }
	| { kind: 'database_file'; file: string; holders: string[] }
	| { kind: 'earlier_file_run'; run_id?: string | null; file: string }
	| { kind: 'upstream_job'; run_id: string; job_key: string; attempt?: number | null }
	| { kind: 'job_running'; run_id: string }
	| { kind: 'group_parent'; run_id: string }
	| { kind: 'retry_delay'; attempt: number; due_at: string }
	| { kind: 'not_before'; time: string; timezone: string; due_at: string };

/** A listing read: the runs it read and a marker for each row of the same window it couldn't. */
export type RunListingWire<W extends RunWire = RunWire> = { runs: W[]; unreadable: { run_id: string; queued_at: string; error: string }[] };

/** A page of the runs list. */
export type RunRowPage<R extends Run = Run> = { rows: RunRow<R>[]; unreadable: UnreadableRun[]; nextCursor: string | null };

/** The server counts children before filtering and counts active and queued runs before applying the tab. */
export type RunPageWire<W extends RunWire = RunWire> = RunListingWire<W> & {
	children: Record<string, number>;
	counts: RunTabCounts;
	next_cursor: string | null;
};

export function runPageQuery(query: RunRowQuery): URLSearchParams {
	return new URLSearchParams({ query: JSON.stringify(query) });
}

export function toRunPage<W extends RunWire, R extends Run>(page: RunPageWire<W>, locationId: string, convert: (wire: W, locationId: string, children: number) => R): RunRowPage<R> & { counts: RunTabCounts } {
	return {
		rows: page.runs.map((wire) => rowOf(convert(wire, locationId, page.children[wire.run_id] ?? 0), wire)),
		unreadable: toUnreadableRuns([page]),
		nextCursor: page.next_cursor,
		counts: page.counts
	};
}

const PERSON = 'principal:';

/** Who requested a run: a person by display name and principal ID, otherwise the trigger or system actor. */
export function requesterOf(wire: RunWire): Principal {
	if (wire.requested_by.startsWith(PERSON)) {
		const id = wire.requested_by.slice(PERSON.length);
		return { kind: 'user', name: id, displayName: wire.requester_name ?? id };
	}
	const actor = wire.requested_by;
	const kind = actor === 'system:scheduler' ? 'scheduler' : actor === 'system:sensor' ? 'sensor' : 'system';
	const name = wire.trigger_name ?? actor;
	return { kind, name, displayName: name };
}

function countsOf(wire: RunWire): NodeCounts {
	const n = (key: string) => wire.node_counts_json[key] ?? 0;
	return {
		success: n('success'),
		warn: n('warn'),
		failed: n('failed') + n('cancelled'),
		skipped: n('skipped'),
		notRun: n('not_run'),
		running: n('running'),
		pending: n('pending')
	};
}

/** The facts of a run every server sends; a product adds its own on top. */
export function toRun(wire: RunWire, locationId: string, childRunCount: number): Run {
	return {
		id: wire.run_id,
		kind: wire.kind,
		origin: wire.origin,
		status: wire.status,
		statusReason: wire.status_reason ?? null,
		cancelRequestedAt: isActiveRun(wire.status) ? (wire.cancel_requested_at ?? null) : null,
		cancelForced: wire.cancel_forced ?? false,
		// A group's cancel stops each running member as the group, not as the person.
		...(wire.cancelled_by ? { cancelledBy: { name: wire.canceller_name ?? null, group: wire.cancelled_by === 'system:group', reason: wire.cancel_reason ?? null } } : {}),
		failure: null,
		jobKey: wire.job_key ?? null,
		parentRunId: wire.parent_run_id ?? null,
		rootRunId: wire.root_run_id,
		childRunCount,
		waitingFor: (wire.waiting_for ?? []).map((w) => ({
			nodeKey: w.node_key, runId: w.run_id ?? null, jobKey: w.job_key ?? null,
			...(w.kind ? { kind: w.kind, requestedAt: w.requested_at ?? undefined } : {})
		})),
		triggerId: wire.trigger_id ?? null,
		triggerName: wire.trigger_name ?? null,
		tickId: wire.tick_id ?? null,
		tickScheduledFor: null,
		rerunOfRunId: wire.rerun_of_run_id ?? null,
		memberAttempt: null,
		narrowing: null,
		settings: {},
		variables: [],
		command: null,
		adhocJobs: [],
		window: null,
		requestedBy: requesterOf(wire),
		priority: wire.priority,
		rewriteHistory: false,
		locationId,
		target: wire.target,
		snapshotId: wire.snapshot_id,
		snapshotName: wire.snapshot_name,
		snapshotGeneration: wire.name_generation ?? wire.snapshot_generation ?? null,
		queuedGeneration: wire.queued_generation,
		gitBranch: wire.git_branch,
		gitDirty: wire.git_dirty,
		gitRevision: wire.git_revision ?? null,
		queuedAt: wire.queued_at,
		launchedAt: wire.launched_at ?? null,
		startedAt: wire.started_at ?? null,
		endedAt: wire.ended_at ?? null,
		lastHeartbeatAt: wire.last_heartbeat_at ?? null,
		nodeCounts: countsOf(wire),
		versionPolicy: null,
		skippedVersions: (wire.skipped_versions ?? []).map((s) => ({ generation: s.generation, job: s.job_key ?? '', reason: s.reason_code, message: s.message })),
		staleReads: [],
		notWaitedFor: (wire.not_waited_for ?? []).map((n) => ({ jobKey: n.job_key, runId: n.run_id ?? null, status: n.status ?? null }))
	};
}

/** Runs in listing order, each with its number of child runs in the listing. */
export function toRuns<W extends RunWire, R extends Run>(wires: W[], locationId: string, convert: (wire: W, locationId: string, children: number) => R): R[] {
	const children = new Map<string, number>();
	for (const w of wires) if (w.parent_run_id) children.set(w.parent_run_id, (children.get(w.parent_run_id) ?? 0) + 1);
	return wires.map((w) => convert(w, locationId, children.get(w.run_id) ?? 0));
}

/** The queue in claim order; a run the read sent without queue state (it started meanwhile) is left out. */
export function queueEntriesOf<W extends RunWire, R extends Run>(wires: W[], locationId: string, convert: (wire: W, locationId: string, children: number) => R): QueueEntry<R>[] {
	const runs = toRuns(wires, locationId, convert);
	return wires.flatMap((wire, i) => (wire.queue ? [{ run: runs[i], position: wire.queue.position, waits: wire.queue.waits.map(toQueueWait) }] : []));
}

function toQueueWait(wait: QueueWaitWire): QueueWait {
	switch (wait.kind) {
		case 'job_concurrency_limit_full':
			return { kind: wait.kind, jobConcurrencyLimit: wait.job_concurrency_limit, holders: wait.holders };
		case 'earlier_run':
			return { kind: wait.kind, runId: wait.run_id ?? null, jobConcurrencyLimit: wait.job_concurrency_limit };
		case 'database_file':
			return { kind: wait.kind, file: wait.file, holders: wait.holders };
		case 'earlier_file_run':
			return { kind: wait.kind, runId: wait.run_id ?? null, file: wait.file };
		case 'upstream_job':
			return { kind: wait.kind, runId: wait.run_id, jobKey: wait.job_key, attempt: wait.attempt ?? null };
		case 'job_running':
		case 'group_parent':
			return { kind: wait.kind, runId: wait.run_id };
		case 'retry_delay':
			return { kind: wait.kind, attempt: wait.attempt, dueAt: wait.due_at };
		case 'not_before':
			return { kind: wait.kind, time: wait.time, timezone: wait.timezone, dueAt: wait.due_at };
	}
}

function rowOf<R extends Run>(run: R, wire: RunWire): RunRow<R> {
	const c = run.nodeCounts;
	const total = c.success + c.warn + c.failed + c.skipped + c.notRun + c.running + c.pending;
	return {
		run,
		eventId: wire.last_event_storage_id,
		progress: { done: total - c.running - c.pending, total },
		waits: [],
		cancelRequestedAt: run.cancelRequestedAt,
		rerunFromFailureCount: UNFINISHED_NODE_STATUSES.reduce((sum, status) => sum + (wire.node_counts_json[status] ?? 0), 0)
	};
}

function inTab(run: Run, tab: RunRowQuery['tab']): boolean {
	if (tab === 'active') return isActiveRun(run.status);
	if (tab === 'queued') return run.status === 'queued';
	if (tab === 'failed') return run.status === 'failed';
	if (tab === 'cancelled') return run.status === 'cancelled';
	return true;
}

/** Whether a run passes a runs-list query, apart from its tab. A node filter is the server's: only matching runs were listed. */
export function runMatches(run: Run, query: RunRowQuery): boolean {
	const f = query.filter ?? {};
	const lower = (xs?: string[]) => (xs?.length ? xs.map((x) => x.toLowerCase()) : null);
	if (query.parentRunId) {
		if (run.parentRunId !== query.parentRunId) return false;
	} else if (!query.includeChildren && run.parentRunId) return false;
	if (query.since && run.queuedAt < query.since) return false;
	if (query.until && run.queuedAt >= query.until) return false;
	if (f.kinds?.length && !f.kinds.includes(run.kind)) return false;
	if (f.origins?.length && !f.origins.includes(run.origin)) return false;
	if (f.statuses?.length && !f.statuses.includes(run.status)) return false;
	const ids = lower(f.ids)?.map((id) => id.replace(/^run-/, ''));
	if (ids && !ids.some((id) => run.id.toLowerCase().startsWith(id))) return false;
	const jobs = lower(f.jobKeys);
	if (jobs && !jobs.includes((run.jobKey ?? '').toLowerCase())) return false;
	if (f.snapshotNames?.length && !f.snapshotNames.includes(run.snapshotName ?? 'default')) return false;
	const trigger = (run.triggerName ?? '').toLowerCase();
	const schedules = lower(f.schedules);
	if (schedules && !(run.origin === 'schedule' && schedules.includes(trigger))) return false;
	const sensors = lower(f.sensors);
	if (sensors && !(run.origin === 'sensor' && sensors.includes(trigger))) return false;
	const by = lower(f.requestedBy);
	if (by && !by.includes(run.requestedBy.name.toLowerCase()) && !by.includes(run.requestedBy.displayName.toLowerCase())) return false;
	const text = f.text?.trim().toLowerCase() ?? '';
	if (text && !`${run.id} ${run.jobKey ?? ''} ${run.triggerName ?? ''} ${run.requestedBy.name} ${run.requestedBy.displayName}`.toLowerCase().includes(text)) return false;
	return true;
}

/** A rows cursor: the offset into the matching rows, then `+N` when N windows older than the newest are loaded. */
export function parseRunCursor(cursor: string | null | undefined): { offset: number; older: number } {
	const [offset, older] = (cursor ?? '0').split('+');
	return { offset: Number(offset) || 0, older: Number(older) || 0 };
}

/** Whether a window of runs was full: its runs and the rows it couldn't read together reached the page size, so older runs may follow. */
export const fullWindow = (window: RunListingWire) => window.runs.length + window.unreadable.length === RUN_WINDOW;

/** A UTC time with its fraction padded to nine digits, so times compare as strings whatever precision each was written with. */
const preciseTime = (at: string) => at.replace(/(?:\.(\d*))?Z$/, (_, fraction: string | undefined) => `.${(fraction ?? '').padEnd(9, '0')}Z`);

/** Older first: by queue time to the nanosecond, as the server compares it, then by id. */
function queuedOrder(a: { queued_at: string; run_id: string }, b: { queued_at: string; run_id: string }) {
	return preciseTime(a.queued_at).localeCompare(preciseTime(b.queued_at)) || a.run_id.localeCompare(b.run_id);
}

/** Where a window ends, for the next to continue after: the older of its last run and its last unreadable row. */
export function windowEnd({ runs, unreadable }: RunListingWire): { queued_at: string; run_id: string } | undefined {
	const tail = [runs.at(-1), unreadable.at(-1)].filter((row) => row !== undefined);
	return tail.sort((a, b) => queuedOrder(a, b))[0];
}

/** The rows a listing couldn't read, as the page names them. */
export const toUnreadableRuns = (windows: RunListingWire[]): UnreadableRun[] => windows.flatMap((w) => w.unreadable.map((u) => ({ id: u.run_id, queuedAt: u.queued_at, error: u.error })));

/** A page over the loaded windows, newest first; once they run out and the oldest was full, the next page loads one more window. */
export function runRowPageOver<W extends RunWire, R extends Run>(windows: RunListingWire<W>[], locationId: string, query: RunRowQuery, convert: (wire: W, locationId: string, children: number) => R): RunRowPage<R> {
	const { offset, older } = parseRunCursor(query.cursor);
	const wires = windows.flatMap((w) => w.runs);
	const runs = toRuns(wires, locationId, convert);
	const matching = runs.flatMap((run, i) => (runMatches(run, query) && inTab(run, query.tab) ? [rowOf(run, wires[i])] : []));
	const limit = query.limit ?? 50;
	const rows = matching.slice(offset, offset + limit);
	const pageNext = offset + limit < matching.length ? String(offset + limit) : null;
	const more = windows.length > 0 && fullWindow(windows[windows.length - 1]);
	const next = pageNext ?? (more ? String(offset + rows.length) : null);
	const loaded = pageNext ? older : older + 1;
	return { rows, unreadable: toUnreadableRuns(windows), nextCursor: next !== null && loaded ? `${next}+${loaded}` : next };
}

/** How many of the listed runs under a query are active and queued, whatever its tab. */
export function runTabCountsOf<W extends RunWire>(wires: W[], locationId: string, query: RunRowQuery): RunTabCounts {
	const runs = toRuns(wires, locationId, toRun).filter((run) => runMatches(run, query));
	return {
		active: runs.filter((r) => isActiveRun(r.status)).length,
		queued: runs.filter((r) => r.status === 'queued').length
	};
}
