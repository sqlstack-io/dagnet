// The facts the location page's view reads, and its pure helpers.

export type LocationProcess = {
	id: string;
	lastSeenAt: string;
	/** `stale` once heartbeats stop; `gone` after deregistering. */
	state: 'live' | 'stale' | 'gone';
};

/** What the view shows of a location; a host's own location type adds to it. */
export type LocationFacts = {
	id: string;
	name: string;
	health: string;
	failedDeploy: { gitRevision: string | null; imageId: string | null; attemptedAt: string; error: string } | null;
	lastLoadError: string | null;
	instances: LocationProcess[];
	snapshot: { id: string; generation: number; gitRevision: string; gitDirty: boolean; gitAuthor: string; publishedAt: string } | null;
	/** Null for local processes; absent when the server doesn't report it. */
	imageId?: string | null;
	jobConcurrencyCapWarnings: { jobKey: string; kind: string; jobConcurrencyLimit: string; amount: number; cap: number; message: string }[];
	releaseRefusal?: { refusedAt: string; reason: string } | null;
};

export type ProcessSummary = {
	/** Live processes, newest first. */
	live: LocationProcess[];
	/** The processes to list below the header line; empty when exactly one is running. */
	listed: LocationProcess[];
};

/**
 * One running process is the normal case and fits on the header line. Show a
 * list when none is running (the recent ones, to see when it stopped) or more
 * than one is (usually a deploy overlap while a new process loads).
 */
export function summariseProcesses(instances: readonly LocationProcess[]): ProcessSummary {
	const byStart = [...instances].sort((a, b) => b.lastSeenAt.localeCompare(a.lastSeenAt));
	const live = byStart.filter((i) => i.state === 'live');
	if (live.length === 1) return { live, listed: [] };
	return { live, listed: live.length > 1 ? live : byStart };
}

/** The first line of a load error, for a one-line summary. */
export function firstLine(text: string): string {
	return text.split('\n', 1)[0].trim();
}

/** Short image ID, e.g. `sha256:4be1c07d9a52` → `4be1c07`. */
export function shortImage(imageId: string | null): string {
	if (!imageId) return '—';
	return imageId.replace(/^sha256:/, '').slice(0, 7);
}

/** How long after its last check-in a process still counts as running; `dgn server` calls a location quiet after the same 90 s. */
export const LIVE_WINDOW_MS = 90_000;

type JobConcurrencyLimitCapped = { kind: 'job_concurrency_limit_capped'; jobs: { job_key: string; kind: string; job_concurrency_limit: string; amount: number; cap: number; message: string }[] };
/** A location's check-in as the server keeps it; `health` is absent on a check-in that reports nothing more. */
export type CheckIn = { received_at: string; report: { session_id: string; health?: { kind: string } | JobConcurrencyLimitCapped } };

/** One process per reporting session, newest check-in first; the server's own job concurrency cap warning is no process. */
export function instancesOf(observations: readonly CheckIn[], now: number): LocationProcess[] {
	const lastSeen = new Map<string, string>();
	for (const o of observations) {
		if (o.report.health?.kind === 'job_concurrency_limit_capped') continue;
		const seen = lastSeen.get(o.report.session_id);
		if (!seen || o.received_at > seen) lastSeen.set(o.report.session_id, o.received_at);
	}
	return [...lastSeen]
		.sort(([, a], [, b]) => b.localeCompare(a))
		.map(([id, lastSeenAt]) => ({ id, lastSeenAt, state: now - Date.parse(lastSeenAt) <= LIVE_WINDOW_MS ? 'live' : 'stale' }));
}

/** The server's newest job concurrency cap warning (observations come newest first): each job or group asking a job concurrency limit for more than this server's cap. */
export function jobConcurrencyCapWarningsOf(observations: readonly CheckIn[]): LocationFacts['jobConcurrencyCapWarnings'] {
	const newest = observations.find((o) => o.report.health?.kind === 'job_concurrency_limit_capped')?.report.health as JobConcurrencyLimitCapped | undefined;
	return (newest?.jobs ?? []).map((w) => ({ jobKey: w.job_key, kind: w.kind === 'job_group' ? 'job_group' : 'job', jobConcurrencyLimit: w.job_concurrency_limit, amount: w.amount, cap: w.cap, message: w.message }));
}
