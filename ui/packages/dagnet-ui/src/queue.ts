import { shortRunId } from './run-id';
import { formatSeconds, formatStamp } from '@sqlstack/ui-kit/time';
import type { Principal } from './principal';

export type QueuedRun = {
	id: string;
	jobKey: string | null;
	parentRunId: string | null;
	priority: number;
	requestedBy: Principal;
	queuedAt: string;
};

/**
 * A node a started run waits for and the run holding it; a run in another location or target is never named (`runId` null).
 * A run listing also names the holder's job (`jobKey`, null for a run of no job); the run's log doesn't.
 */
export type NodeWait = { nodeKey: string; runId: string | null; jobKey?: string | null; kind?: 'capacity_busy'; requestedAt?: string };

/** Why the scheduler can't claim a queued run yet; a run in another location or target is never named (`runId` null). */
export type QueueWait =
	/** Running runs of the same location and target hold the slots of a job concurrency limit this run takes. */
	| { kind: 'job_concurrency_limit_full'; jobConcurrencyLimit: string; holders: string[] }
	/** An earlier queued run takes the same job concurrency limit, so it goes first. */
	| { kind: 'earlier_run'; runId: string | null; jobConcurrencyLimit: string }
	/** Runs of the location hold the local database file this run opens, which one process opens at a time; a holder in another target is not named. */
	| { kind: 'database_file'; file: string; holders: string[] }
	/** An earlier queued run of the location opens the same database file, so it goes first. */
	| { kind: 'earlier_file_run'; runId: string | null; file: string }
	| { kind: 'job_running'; runId: string }
	/** `attempt` is set while the group retries that job: its attempt number, from 2. */
	| { kind: 'upstream_job'; runId: string; jobKey: string; attempt: number | null }
	/** A child run waits for its group run to start. */
	| { kind: 'group_parent'; runId: string }
	/** A retry of a failed run waits out the job's `[retry]` delay. */
	| { kind: 'retry_delay'; attempt: number; dueAt: string }
	/** A group member waits for its `not_before` time of day after the run fell due at `dueAt`. */
	| { kind: 'not_before'; time: string; timezone: string; dueAt: string };

export type QueueEntry<Run extends QueuedRun> = {
	run: Run;
	position: number;
	waits: QueueWait[];
};

export type WaitPart = { text: string; href?: string; code?: boolean };

const runLink = (id: string): WaitPart => ({ text: `run ${shortRunId(id)}`, href: `/runs/${id}` });

/**
 * A queue wait as short linkable facts, e.g. "Writing orders · run 7f3a"; `waitTechnical` gives the
 * scheduler's own wording for the tooltip.
 */
export function describeWait(wait: QueueWait): WaitPart[] {
	switch (wait.kind) {
		case 'job_concurrency_limit_full':
			return [
				{ text: `${wait.jobConcurrencyLimit} limit reached · ` },
				...wait.holders.flatMap((id, i) => [...(i ? [{ text: ', ' }] : []), runLink(id)])
			];
		case 'earlier_run':
			return [{ text: 'Behind ' }, wait.runId ? runLink(wait.runId) : { text: 'a run elsewhere' }, { text: ` · ${wait.jobConcurrencyLimit} limit` }];
		case 'database_file':
			return [
				{ text: `Waiting for ${wait.file} · ` },
				...(wait.holders.length ? wait.holders.flatMap((id, i) => [...(i ? [{ text: ', ' }] : []), runLink(id)]) : [{ text: 'in use by another target' }])
			];
		case 'earlier_file_run':
			return [{ text: 'Behind ' }, wait.runId ? runLink(wait.runId) : { text: 'a run in another target' }, { text: ` · ${wait.file}` }];
		case 'job_running':
			return [{ text: 'Job running · ' }, runLink(wait.runId)];
		case 'upstream_job':
			return [{ text: 'After ' }, { text: wait.jobKey || shortRunId(wait.runId), href: `/runs/${wait.runId}` }, ...(wait.attempt ? [{ text: ' · retrying' }] : [])];
		case 'group_parent':
			return [{ text: 'Job group run ' }, { text: shortRunId(wait.runId), href: `/runs/${wait.runId}` }, { text: ' not started' }];
		case 'retry_delay':
			return [{ text: `Retry ${wait.attempt} at ${formatStamp(wait.dueAt)}` }];
		case 'not_before':
			return [{ text: `Waiting until ${wait.time} ${wait.timezone}` }];
	}
}

export function capacityWait(wait: NodeWait, now: number): string {
	const start = Date.parse(wait.requestedAt ?? '');
	return Number.isFinite(start) ? `capacity busy for ${formatSeconds(Math.max(0, now - start) / 1000)}` : 'capacity busy';
}

/** Why each node is waiting, with links only to visible holders. */
export function describeNodeWaits(waits: NodeWait[], now = Date.now()): WaitPart[] {
	return [
		{ text: 'Waiting for ' },
		...waits.flatMap((w, i) => [
			...(i ? [{ text: ', ' }] : []),
			{ text: w.nodeKey, href: `/catalog/${w.nodeKey}` },
			{ text: ' (' },
			...(w.kind === 'capacity_busy' ? [{ text: capacityWait(w, now) + (w.runId ? ', ' : '') }] : []),
			...(w.runId ? [runLink(w.runId)] : w.kind ? [] : [{ text: 'a run elsewhere' }]),
			{ text: w.runId && w.jobKey ? `, ${w.jobKey})` : ')' }
		])
	];
}

/** The scheduler's own account of each node wait, for tooltips and debugging. */
export function nodeWaitTechnical(waits: NodeWait[]): string {
	return waits.map((w) => w.kind === 'capacity_busy'
		? `capacity_busy: ${w.nodeKey}${w.requestedAt ? ` since ${w.requestedAt}` : ''}`
		: `write claim on ${w.nodeKey} held by ${w.runId ?? 'another location or target'}${w.runId && w.jobKey ? ` (job ${w.jobKey})` : ''}`).join('\n');
}

/** The wait as one plain line without links, for status lines and summaries. */
export function waitText(wait: QueueWait): string {
	return describeWait(wait)
		.map((p) => p.text)
		.join('');
}

/** The scheduler's own name for a wait, for tooltips and debugging. */
export function waitTechnical(wait: QueueWait): string {
	switch (wait.kind) {
		case 'job_concurrency_limit_full':
			return `job concurrency limit ${wait.jobConcurrencyLimit} full, slots held by ${wait.holders.join(', ')}`;
		case 'earlier_run':
			return `${wait.runId ?? 'a run elsewhere'} is ahead on job concurrency limit ${wait.jobConcurrencyLimit} (priority, then queue order)`;
		case 'database_file':
			return `database file ${wait.file} open in ${wait.holders.length ? wait.holders.join(', ') : 'another target'}; one process opens it at a time`;
		case 'earlier_file_run':
			return `${wait.runId ?? 'a run in another target'} is ahead on database file ${wait.file} (priority, then queue order)`;
		case 'job_running':
			return `job already running in ${wait.runId}`;
		case 'upstream_job':
			return `upstream job ${wait.jobKey} (${wait.runId}) still active${wait.attempt ? `, attempt ${wait.attempt}` : ''}`;
		case 'group_parent':
			return `group run ${wait.runId} not running yet`;
		case 'retry_delay':
			return `retry ${wait.attempt}, not before ${wait.dueAt}`;
		case 'not_before':
			return `not_before ${wait.time} ${wait.timezone}, for the run due at ${wait.dueAt}`;
	}
}

/**
 * Nodes a lost run blocks while its statements may still write them, until they clear by themselves or someone confirms
 * its statements stopped. `writer` is who its run process wrote as, as its host reported it, or null when it reported none.
 */
export type LostRunBlock = { runId: string; nodeKeys: string[]; lostAt: string; clearsAt: string; writer: string | null };

/** A lost run's block as DagNet's server sends it. */
export function toLostRunBlock(b: { run_id: string; node_keys: string[]; lost_at: string; clears_at: string; writer?: string | null }): LostRunBlock {
	return { runId: b.run_id, nodeKeys: b.node_keys, lostAt: b.lost_at, clearsAt: b.clears_at, writer: b.writer ?? null };
}
