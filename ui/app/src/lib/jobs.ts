// What the jobs, triggers and providers pages read of `dgn server`: its published declarations, shaped for the shared views.
import type { components } from '@sqlstack/dagnet-ui/schema';
import type { JobFacts } from '@sqlstack/dagnet-ui/job-detail';
import type { JobRow } from '@sqlstack/dagnet-ui/jobs';
import type { ProviderUsage } from '@sqlstack/dagnet-ui/provider-usage';
import { toRun, type RunListingWire } from '@sqlstack/dagnet-ui/run-wire';
import type { RunRef } from '@sqlstack/dagnet-ui/run-status';
import type { Run, RunVariable } from '@sqlstack/dagnet-ui/runs';
import type { SensorEvaluation } from '@sqlstack/dagnet-ui/sensors';
import type { Tick } from '@sqlstack/dagnet-ui/ticks';
import type { Trigger, TriggerDetail, TriggerKind } from '@sqlstack/dagnet-ui/triggers';
import { ApiError } from '@sqlstack/dagnet-ui/api-errors';
import { groupMembersOf, type JobGroupMember } from '@sqlstack/dagnet-ui/group-waits';
import { read } from '$lib/runs';

type Wire = components['schemas'];
type Scope = { locationId: string; target: string };

/** A provider with the code and jobs that use it. */
export type Provider = ProviderUsage;

/** What an asset schedule or sensor declares, as the server shows it. */
type Declared = {
	description?: string;
	default_status?: 'running' | 'paused';
	schedule?: { kind: 'cron'; expression: string; timezone: string } | { kind: string; times?: string[] };
	when?: { kind: string; job_key?: string; kinds?: string[] } | null;
	minimum_interval_seconds?: number;
	declared_at?: { path: string; line: number } | null;
	function?: string;
	timeout_seconds?: number | null;
};

const base = (scope: Scope) => `/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}`;
const refOf = (run: Run): RunRef => ({ id: run.id, status: run.status, startedAt: run.startedAt, endedAt: run.endedAt });

async function recentRuns(scope: Scope): Promise<Run[]> {
	const listed = await read<RunListingWire>(`${base(scope)}/runs?limit=100`);
	return listed.runs.map((r) => toRun(r, scope.locationId, 0));
}

function kindOf(d: Declared): TriggerKind {
	if (d.schedule) return d.schedule.kind === 'cron' ? 'cron_schedule' : 'calendar_schedule';
	return d.when ? 'job_sensor' : 'polling_sensor';
}

function cadenceOf(d: Declared): string {
	const s = d.schedule;
	if (s) return 'expression' in s ? `${s.expression} (${s.timezone})` : `${s.times?.length ?? 0} calendar times`;
	if (!d.when) return `every ${d.minimum_interval_seconds ?? 30}s`;
	return `when ${d.when.job_key ?? 'a job'} ${(d.when.kinds ?? []).join(' or ')}`;
}

function toTick(wire: Wire['TickRecord']): Tick {
	return {
		id: wire.tick_id,
		scheduledFor: wire.scheduled_for,
		evaluatedAt: wire.evaluated_at,
		outcome: wire.outcome,
		runId: wire.run_id ?? null,
		coveredByRunId: wire.covered_by_run_id ?? null,
		activeRunId: wire.active_run_id ?? null,
		lateBySeconds: Math.max(0, Math.round((Date.parse(wire.evaluated_at) - Date.parse(wire.scheduled_for)) / 1000)),
		catchUp: wire.missed_count != null,
		missed: wire.missed_count != null && wire.first_missed_at && wire.last_missed_at ? { count: wire.missed_count, firstAt: wire.first_missed_at, lastAt: wire.last_missed_at } : null
	};
}

/** One sensor tick as the views show it; a custom cursor shows as written, a built-in one by its event position. */
export function toEvaluation(wire: Wire['PersonSensorEvaluation']): SensorEvaluation {
	const cursor = (c: Wire['PersonSensorCursor'] | null | undefined) => (c ? (c.custom ?? (c.event_storage_id > 0 ? `event ${c.event_storage_id}` : null)) : null);
	return {
		id: wire.evaluation_id,
		outcome: wire.outcome as SensorEvaluation['outcome'],
		requestedAt: wire.requested_at,
		finishedAt: wire.finished_at ?? null,
		cursorBefore: cursor(wire.cursor_before),
		cursorAfter: cursor(wire.cursor_after),
		eventId: wire.event_id ?? null,
		eventSummary: wire.event_summary ?? null,
		runIds: wire.run_ids,
		skipReason: wire.skip_reason ?? null,
		skippedFor: wire.skipped_for,
		failureCode: wire.failure_code ?? null,
		error: wire.error ?? null,
		abandonedBecause: wire.abandoned_because ?? null,
		skippedBy: wire.skipped_by ?? null,
		unreadable: wire.unreadable ?? null,
		definitionFingerprint: wire.definition_fingerprint
	};
}

function toTrigger(wire: Wire['PersonTriggerRecord_AssetDocument'], runs: Run[]): Trigger {
	const d = wire.definition_json as Declared;
	const cron = d.schedule && 'expression' in d.schedule ? d.schedule : null;
	// Group children copy the group's trigger, so only top-level runs are the trigger's own.
	const recent = runs.filter((r) => r.triggerId === wire.trigger_id && !r.parentRunId).slice(0, 5).map(refOf);
	return {
		id: wire.trigger_id,
		name: wire.name,
		type: d.schedule ? 'schedule' : 'sensor',
		kind: kindOf(d),
		description: d.description ?? '',
		jobKey: wire.job_key ?? null,
		cadence: cadenceOf(d),
		selection: [],
		cron: cron?.expression ?? null,
		timezone: cron?.timezone ?? null,
		defaultState: d.default_status ?? 'running',
		state: wire.status,
		nextDueAt: wire.next_due_at ?? null,
		lastTick: wire.latest_tick ? toTick(wire.latest_tick) : null,
		lastSensorTick: wire.latest_sensor_tick ? toEvaluation(wire.latest_sensor_tick) : null,
		lastRun: recent[0] ?? null,
		recentRuns: recent,
		sourceFile: d.declared_at ? `${d.declared_at.path}:${d.declared_at.line}` : wire.declaration ? `${wire.declaration.source_file}:${wire.declaration.line}` : null,
		definitionChanged: false
	};
}

export async function listTriggers(scope: Scope): Promise<Trigger[]> {
	const [wires, runs] = await Promise.all([read<Wire['PersonTriggerRecord_AssetDocument'][]>(`${base(scope)}/triggers`), recentRuns(scope)]);
	return wires.map((wire) => toTrigger(wire, runs));
}

export async function listJobs(scope: Scope): Promise<(JobRow & { nodes: string[] })[]> {
	const [jobs, triggers, runs] = await Promise.all([read<Wire['JobRecord_AssetDocument'][]>(`${base(scope)}/jobs`), listTriggers(scope), recentRuns(scope)]);
	return jobs.map((job) => {
		const last = runs.find((r) => r.jobKey === job.job_key && !r.parentRunId);
		return {
			key: job.job_key,
			kind: job.kind === 'job_group' ? 'job_group' : 'job',
			description: job.description,
			select: job.select ?? null,
			nodeCount: job.selection.length,
			nodes: job.selection,
			overlap: job.overlap,
			onFailure: job.on_failure ? { retries: job.on_failure.retries, retryDelaySeconds: job.on_failure.retry_delay_seconds } : null,
			owner: job.owner ?? null,
			sourceFile: job.declared_at ? `${job.declared_at.path}:${job.declared_at.line}` : null,
			triggerIds: triggers.filter((t) => t.jobKey === job.job_key).map((t) => t.id),
			lastRun: last ? refOf(last) : null
		};
	});
}

export async function listProviders(scope: Scope): Promise<Provider[]> {
	const read_ = await read<Wire['ProvidersRead']>(`${base(scope)}/providers`);
	return read_.providers.map((p) => ({
		name: p.name,
		className: p.class,
		description: p.description,
		sourceFile: p.path,
		settings: p.settings.map((s) => ({ name: s.name, type: s.type, required: s.required, secret: s.secret, env: s.env, description: s.description ?? null, missing: s.missing ?? false })),
		usedBy: p.used_by,
		nodes: p.nodes ?? [],
		jobs: p.jobs ?? [],
		jobNodes: p.job_nodes ?? {}
	}));
}

/** One published job or job group as its page shows it; null when the snapshot has none by that name. */
/** A job as its page shows it: the shared facts, the nodes it selects, and a group's members as its graph draws them. */
export type DagJob = Omit<JobFacts, 'groupMembers'> & { nodes: string[]; groupMembers: JobGroupMember[] | null };

export async function readJob(scope: Scope, name: string): Promise<DagJob | null> {
	let job: Wire['JobDetailRecord_AssetDocument_Vec_AssetDocument'];
	try {
		job = await read(`${base(scope)}/jobs/${encodeURIComponent(name)}`);
	} catch (error) {
		if (error instanceof ApiError && error.status === 404) return null;
		throw error;
	}
	const triggers = await listTriggers(scope);
	return {
		key: job.job_key,
		kind: job.kind === 'job_group' ? 'job_group' : 'job',
		description: job.description,
		select: job.select ?? null,
		nodeCount: job.selection.length,
		overlap: job.overlap,
		onFailure: job.on_failure ? { retries: job.on_failure.retries, retryDelaySeconds: job.on_failure.retry_delay_seconds } : null,
		owner: job.owner ?? null,
		sourceFile: job.declared_at ? `${job.declared_at.path}:${job.declared_at.line}` : job.declaration ? `${job.declaration.source_file}:${job.declaration.line}` : null,
		triggerIds: triggers.filter((t) => t.jobKey === job.job_key).map((t) => t.id),
		lastRun: null,
		pools: job.pools.map((p) => ({ pool: p.pool, amount: p.amount, limit: p.limit, cap: p.cap ?? null, serverLimit: p.server_limit, clamped: p.clamped, sharedWith: p.shared_with })),
		resolvedConcurrency: job.resolved_concurrency ?? null,
		members: job.kind === 'job_group' ? job.members.map((m) => m.job_key) : null,
		declaration: job.declaration ? { sourceFile: job.declaration.source_file, line: job.declaration.line, code: job.declaration.code } : null,
		exclude: job.exclude ? job.exclude.split(/\s+/).filter(Boolean) : [],
		settings: Object.keys(job.settings).length ? (job.settings as Record<string, string | boolean>) : null,
		// The asset host publishes each variable as a { name, value } document.
		variables: job.variables as unknown as RunVariable[],
		targets: job.targets.length ? job.targets : null,
		nodes: job.selection,
		groupMembers: job.kind === 'job_group' ? groupMembersOf(job.members) : null,
		memberOf: job.member_of
	};
}

/** The runs of one job or job group, newest first; a group's member runs are its own. */
export async function jobRuns(scope: Scope, name: string): Promise<Run[]> {
	return (await recentRuns(scope)).filter((r) => r.jobKey === name && !r.parentRunId);
}

/** A group's last `count` runs, oldest first, each with its member runs by job, from the newest window of runs. */
export async function groupHistory(scope: Scope, group: string, count = 14): Promise<{ run: Run; members: Map<string, Run> }[]> {
	const runs = await recentRuns(scope);
	const own = runs.filter((r) => r.jobKey === group && !r.parentRunId).slice(0, count).reverse();
	return own.map((run) => ({ run, members: new Map(runs.filter((r) => r.parentRunId === run.id).map((r) => [r.jobKey ?? r.id, r])) }));
}

/** One schedule or sensor with its ticks and, for a sensor, its state; null when none has that id. */
export async function readTrigger(scope: Scope, id: string): Promise<TriggerDetail | null> {
	const [wires, runs] = await Promise.all([read<Wire['PersonTriggerRecord_AssetDocument'][]>(`${base(scope)}/triggers`), recentRuns(scope)]);
	const wire = wires.find((w) => w.trigger_id === id);
	if (!wire) return null;
	const trigger = toTrigger(wire, runs);
	const d = wire.definition_json as Declared;
	const path = `${base(scope)}/triggers/${encodeURIComponent(id)}`;
	const [ticks, state] = await Promise.all([
		read<Wire['TickRecord'][]>(`${path}/ticks`),
		trigger.type === 'sensor' ? read<Wire['PersonSensorState']>(`${path}/sensor`) : Promise.resolve(null)
	]);
	const cursor = state?.cursor ? (state.cursor.custom ?? (state.cursor.event_storage_id > 0 ? `event ${state.cursor.event_storage_id}` : null)) : null;
	const last = state?.evaluations[0];
	return {
		...trigger,
		declaration: wire.declaration ? { sourceFile: wire.declaration.source_file, line: wire.declaration.line, code: wire.declaration.code } : null,
		targets: null,
		catchUp: null,
		upcoming: wire.upcoming ?? null,
		calendar: null,
		sensor: state && {
			condition: trigger.cadence,
			action: `${d.function ?? wire.name}()`,
			nodeConditions: [],
			minimumIntervalSeconds: d.minimum_interval_seconds ?? 30,
			timeoutSeconds: d.timeout_seconds ?? null,
			cursor,
			cursorUpdatedAt: null,
			cursorKnown: true,
			currentFingerprint: state.definition_fingerprint,
			lastEvaluatedFingerprint: last?.definition_fingerprint ?? null,
			failing: state.failing ? { reason: state.failing.reason ?? null, since: state.failing.since, failedTicks: state.failing.failed_ticks, eventId: state.failing.event_id ?? null, eventSummary: state.failing.event_summary ?? null } : null,
			paused: state.paused ? { backlog: state.paused.backlog, pausedAt: state.paused.paused_at ?? null, onResume: state.paused.on_resume ?? null, canSkip: state.paused.can_skip } : null
		},
		ticks: ticks.map(toTick),
		evaluations: state ? state.evaluations.map(toEvaluation) : null,
		runRequests: state ? state.run_requests.map((r) => ({ runKey: r.run_key, runId: r.run_id, evaluationId: r.evaluation_id, requestedAt: r.queued_at, runStatus: r.status })) : null,
		stateHistory: null
	};
}
