// What the Health page and Overview read of `dgn server`: the chosen location target's check-ins and verdict, the
// publication it serves, and the server's live problems.
import type { components } from '@sqlstack/dagnet-ui/schema';
import { instancesOf, poolCapWarningsOf, type LocationFacts } from '@sqlstack/dagnet-ui/location-detail';
import { problemsAt, toProblems, type Problem } from '@sqlstack/dagnet-ui/problems';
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

/** How far back the page looks for the served publication. */
const SNAPSHOTS = 100;

const base = (scope: Scope) => `/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}`;

export async function readTargetHealth(scope: Scope, name: string, now: number): Promise<TargetHealth> {
	const [health, current, snapshots] = await Promise.all([
		read<Wire['PersonLocationHealth_AssetLocationState_ProblemFact_NoExtra_AssetReport_NoExtra']>(`${base(scope)}/health`),
		// The smallest read that names the served publication.
		read<{ snapshot_id?: string | null }>(`${base(scope)}/selection/variables`),
		read<Wire['PublishedSnapshot_AssetDocument'][]>(`${base(scope)}/snapshots?limit=${SNAPSHOTS}`)
	]);
	const served = snapshots.find((s) => s.snapshot_id === current.snapshot_id) ?? null;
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
		poolCapWarnings: poolCapWarningsOf(health.observations),
		releaseRefusal: health.release_refusal ? { refusedAt: health.release_refusal.refused_at, reason: health.release_refusal.reason } : null,
		snapshot: served
			? { id: served.snapshot_id, generation: served.generation, gitRevision: served.git_revision ?? '', gitDirty: served.git_dirty, gitAuthor: served.git_author ?? '', publishedAt: served.published_at }
			: null,
		version: served?.version ?? null
	};
}

/** The server's live problems that reach this location target, worst first. */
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
