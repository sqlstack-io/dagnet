// What the Health page and Overview read of `dgn server`: the chosen location target's check-ins and verdict, the
// publication it serves, and the server's live problems.
import { createContext } from 'svelte';
import type { components } from '@sqlstack/dagnet-ui/schema';
import { instancesOf, jobConcurrencyCapWarningsOf, type LocationFacts } from '@sqlstack/dagnet-ui/location-detail';
import type { LocationRow } from '@sqlstack/dagnet-ui/locations';
import { problemsAt, toProblems, type Problem } from '@sqlstack/dagnet-ui/problems';
import { toPlatformHealth, type PlatformHealth } from '@sqlstack/dagnet-ui/scheduler';
import { read } from '$lib/runs';
import { locationKey } from '$lib/settings';

type Wire = components['schemas'];
type Scope = { locationId: string; target: string };

/** A location target as the Health page shows it. */
export type TargetHealth = LocationFacts & {
	target: string;
	verdict: Wire['LocationVerdict_ProblemFact'];
	/** The dgn version that published the served snapshot. */
	version: string | null;
};

const base = (scope: Scope) => `/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}`;

/** The unfiltered history reserves its first row for the serving version. */
export async function readPublications(scope: Scope) {
	const snapshots = await read<Wire['PublicationSummary'][]>(`${base(scope)}/publication-history?limit=1`);
	return { served: snapshots.find((s) => s.serving) ?? null };
}

export const publicationGroups = (scope: Scope) => read<Wire['PublicationGroup'][]>(`${base(scope)}/publication-groups`);

export function olderPublications(scope: Scope, name: string, before: number) {
	const query = new URLSearchParams({ name, before_generation: String(before), limit: '100' });
	return read<Wire['PublicationSummary'][]>(`${base(scope)}/publication-history?${query}`);
}

export async function readTargetHealth(scope: Scope, name: string, now: number): Promise<TargetHealth> {
	const [health, { served }] = await Promise.all([
		read<Wire['PersonLocationHealth_AssetLocationState_ProblemFact_NoExtra_AssetReport_NoExtra']>(`${base(scope)}/health`),
		readPublications(scope)
	]);
	const failed = health.failed_deploy;
	return {
		id: locationKey(scope),
		name,
		target: scope.target,
		health: health.state,
		verdict: health.verdict,
		failedDeploy: failed ? { gitRevision: failed.git_revision ?? null, imageId: failed.image_id ?? null, attemptedAt: failed.attempted_at, error: failed.error ?? '' } : null,
		lastLoadError: null,
		instances: instancesOf(health.observations, now),
		imageId: null,
		jobConcurrencyCapWarnings: jobConcurrencyCapWarningsOf(health.observations),
		releaseRefusal: health.release_refusal ? { refusedAt: health.release_refusal.refused_at, reason: health.release_refusal.reason } : null,
		snapshot: served
			? { id: served.snapshot_id, generation: served.generation, gitRevision: served.git_revision ?? '', gitDirty: served.git_dirty, gitAuthor: served.git_author ?? '', publishedAt: served.published_at }
			: null,
		version: served?.version ?? null
	};
}

/** A row of the Locations page. */
export type LocationSummary = LocationRow & Pick<TargetHealth, 'target' | 'verdict' | 'version'>;

/** Every location target the person may view, with its health and its open problems. */
export async function listLocations(choices: readonly { location_id: string; name: string; target: string }[], now: number): Promise<LocationSummary[]> {
	const [all, healths] = await Promise.all([
		read<Wire['PlatformProblems_AssetLocationState_NoExtra']>('/platform/problems').then((p) => toProblems(p, now)),
		Promise.all(choices.map((c) => readTargetHealth({ locationId: c.location_id, target: c.target }, c.name, now)))
	]);
	return healths.map((h, i) => ({
		...h,
		id: choices[i].location_id,
		activeProblems: problemsAt(all, h.id).length,
		liveInstances: h.instances.filter((p) => p.state === 'live').length,
		lastSeenAt: h.instances[0]?.lastSeenAt ?? null
	}));
}

export const [getCalendars, setCalendars] = createContext<() => readonly (Wire['LowCalendar'] | Wire['CalendarProgress'])[]>();

/** The sidebar and calendar notices share the same permission-filtered read. */
export async function problemSummary() {
	const problems = await read<Wire['PlatformProblems_AssetLocationState_NoExtra']>('/platform/problems');
	const renewals = problems.calendar_renewals ?? [];
	const renewable = new Set(renewals.map(c => c.trigger_id));
	const finite = (problems.low_calendars ?? []).filter(c => !renewable.has(c.trigger_id));
	return { count: toProblems(problems, Date.now()).length, calendars: [...finite, ...renewals] };
}

/** The server's live problems that reach this location target, worst first. */
/** The scheduler's lease and the servers that checked in, for the server strip on Locations. */
export async function readPlatformHealth(): Promise<PlatformHealth> {
	return toPlatformHealth(await read<Wire['PlatformProblems_AssetLocationState_NoExtra']>('/platform/problems'));
}

/** The server's own open problems, outside any one location, such as a stopped scheduler. */
export async function listServerProblems(now: number): Promise<Problem[]> {
	return toProblems(await read<Wire['PlatformProblems_AssetLocationState_NoExtra']>('/platform/problems'), now).filter((p) => p.locationKey === null);
}

export async function listProblems(scope: Scope, now: number): Promise<Problem[]> {
	const problems = problemsAt(toProblems(await read<Wire['PlatformProblems_AssetLocationState_NoExtra']>('/platform/problems'), now), locationKey(scope));
	return problems.sort((a, b) => Number(b.stopsRuns) - Number(a.stopsRuns) || (a.severity === b.severity ? 0 : a.severity === 'critical' ? -1 : 1));
}

const FACTS: Record<Wire['ProblemFact'], string> = {
	healthy: 'Healthy',
	not_checking_in: 'Not checking in',
	work_refused: 'Refusing work',
	schedule_overdue: 'Schedules late',
	trigger_skipped: 'Trigger needs attention',
	calendar_low: 'Calendar running out of dates',
	calendar_times_dropped: 'Calendar times dropped',
	sensor_rechecked: 'Sensor checked again',
	event_skipped: 'Event skipped'
};

/** The target's worst open fact in words, coloured by whether it stops runs. */
export function verdictWords(verdict: Wire['LocationVerdict_ProblemFact']): { color: string; label: string; help: string } {
	if (verdict.fact === 'healthy') return { color: 'var(--sb-success)', label: FACTS.healthy, help: 'Nothing is wrong with this location.' };
	const stops = verdict.tier === 'stops_runs';
	return {
		color: stops ? 'var(--sb-error)' : 'var(--sb-warning)',
		label: FACTS[verdict.fact],
		help: stops ? 'The worst open problem here stops runs from starting.' : 'The worst open problem here needs attention; runs still start.'
	};
}
