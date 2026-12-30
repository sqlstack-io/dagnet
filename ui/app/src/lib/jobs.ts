import { jobFields, jobConcurrencyLimits, refOf, triggerRuns } from '@sqlstack/dagnet-ui/jobs';
// What the jobs, triggers and providers pages read of `dgn server`: its published declarations, shaped for the shared views.
import type { components } from '@sqlstack/dagnet-ui/schema';
import type { JobFacts } from '@sqlstack/dagnet-ui/job-detail';
import type { JobRow } from '@sqlstack/dagnet-ui/jobs';
import { providerFields, type ProviderUsage } from '@sqlstack/dagnet-ui/provider-usage';
import { toRun, type RunListingWire } from '@sqlstack/dagnet-ui/run-wire';
import type { Run, RunVariable } from '@sqlstack/dagnet-ui/runs';
import { toEvaluation, shownCursor } from '@sqlstack/dagnet-ui/sensors';
import { toTick } from '@sqlstack/dagnet-ui/ticks';
import type { Trigger, TriggerDetail, TriggerKind } from '@sqlstack/dagnet-ui/triggers';
import { ApiError } from '@sqlstack/dagnet-ui/api-errors';
import { groupMembersOf, type JobGroupMember } from '@sqlstack/dagnet-ui/group-waits';
import { read } from '$lib/runs';
import { place } from '$lib/place.svelte';
import { namedProject } from '$lib/snapshots';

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

async function recentRuns(scope: Scope): Promise<Run[]> {
	const name = place.snapshot?.name ?? 'default';
	const listed = await read<RunListingWire>(`${base(scope)}/runs?limit=100`);
	return listed.runs.filter(r => (r.snapshot_name ?? 'default') === name).map((r) => toRun(r, scope.locationId, 0));
}

function kindOf(d: Declared): TriggerKind {
	if (d.schedule) return d.schedule.kind === 'cron' ? 'cron_schedule' : 'calendar_schedule';
	return d.when ? 'job_sensor' : 'polling_sensor';
}

function cadenceOf(d: Declared): string {
	const s = d.schedule;
	if (s) return 'expression' in s ? `${s.expression} (${s.timezone})` : `${s.times?.length ?? 0} calendar ${s.times?.length === 1 ? 'time' : 'times'}`;
	if (!d.when) return `every ${d.minimum_interval_seconds ?? 30}s`;
	return `when ${d.when.job_key ?? 'a job'} ${(d.when.kinds ?? []).join(' or ')}`;
}

function toTrigger(wire: Omit<Wire['PersonTriggerRecord_AssetDocument'], 'definition_json'> & { definition_json: unknown }, runs: Run[]): Trigger {
	const d = wire.definition_json as Declared;
	const cron = d.schedule && 'expression' in d.schedule ? d.schedule : null;
	const recent = triggerRuns(runs, wire.trigger_id);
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
	if (place.snapshot) {
		const { schedules, sensors } = await namedProject(scope, place.snapshot.name);
		return [...Object.entries(schedules), ...Object.entries(sensors)].map(([name, definition]) => ({
			...toTrigger({ name, trigger_id: `${'schedule' in definition ? 'schedule' : 'sensor'}:${name}`, status: 'paused',
				job_key: 'job_key' in definition ? definition.job_key : null, definition_json: definition, upcoming: [] }, []),
			inactive: true
		}));
	}
	const [wires, runs] = await Promise.all([read<Wire['PersonTriggerRecord_AssetDocument'][]>(`${base(scope)}/triggers`), recentRuns(scope)]);
	return wires.map((wire) => toTrigger(wire, runs));
}

export async function jobDefinitions(scope: Scope) {
	return place.snapshot ? (await namedProject(scope, place.snapshot.name)).jobs : read<Wire['JobRecord_AssetDocument'][]>(`${base(scope)}/jobs`);
}

export async function listJobs(scope: Scope): Promise<(JobRow & { nodes: string[] })[]> {
	const [jobs, triggers, runs] = await Promise.all([jobDefinitions(scope), listTriggers(scope), recentRuns(scope)]);
	return jobs.map((job) => {
		const last = runs.find((r) => r.jobKey === job.job_key && !r.parentRunId);
		return {
			...jobFields(job, triggers),
			owner: job.owner ?? null,
			lastRun: last ? refOf(last) : null
		};
	});
}

export async function listProviders(scope: Scope): Promise<Provider[]> {
	const read_ = place.snapshot ? await namedProject(scope, place.snapshot.name) : await read<Wire['ProvidersRead']>(`${base(scope)}/providers`);
	return read_.providers.map((p) => ({
		...providerFields(p),
		usedBy: p.used_by
	}));
}

/** One published job or job group as its page shows it; null when the snapshot has none by that name. */
/** A job as its page shows it: the shared facts, the nodes it selects, and a group's members as its graph draws them. */
export type DagJob = Omit<JobFacts, 'groupMembers'> & { nodes: string[]; groupMembers: JobGroupMember[] | null };

export async function readJob(scope: Scope, name: string): Promise<DagJob | null> {
	let job: Wire['JobDetailRecord_AssetDocument_Vec_AssetDocument'];
	try {
		if (place.snapshot) {
			const found = (await namedProject(scope, place.snapshot.name)).jobs.find(j => j.job_key === name);
			if (!found) return null;
			job = found;
		} else job = await read(`${base(scope)}/jobs/${encodeURIComponent(name)}`);
	} catch (error) {
		if (error instanceof ApiError && error.status === 404) return null;
		throw error;
	}
	const triggers = await listTriggers(scope);
	return {
		...jobFields(job, triggers),
		owner: job.owner ?? null,
		sourceFile: job.declared_at ? `${job.declared_at.path}:${job.declared_at.line}` : job.declaration ? `${job.declaration.source_file}:${job.declaration.line}` : null,
		lastRun: null,
		jobConcurrencyLimits: jobConcurrencyLimits(job.job_concurrency_limits),
		resolvedConcurrency: job.resolved_concurrency ?? null,
		members: job.kind === 'job_group' ? job.members.map((m) => m.job_key) : null,
		declaration: job.declaration ? { sourceFile: job.declaration.source_file, line: job.declaration.line, code: job.declaration.code } : null,
		exclude: job.exclude ? job.exclude.split(/\s+/).filter(Boolean) : [],
		settings: Object.keys(job.settings).length ? (job.settings as Record<string, string | boolean>) : null,
		// The asset host publishes each variable as a { name, value } document.
		variables: job.variables as unknown as RunVariable[],
		targets: job.targets.length ? job.targets : null,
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
	if (place.snapshot) {
		const trigger = (await listTriggers(scope)).find((t) => t.id === id);
		return trigger ? { ...trigger, declaration: null, targets: null, catchUp: null, upcoming: null, calendar: null, sensor: null, ticks: [], evaluations: null, runRequests: null, stateHistory: null } : null;
	}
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
	const cursor = shownCursor(state?.cursor);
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
