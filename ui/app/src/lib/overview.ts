// What Overview reads of `dgn server`: the runs that failed or are running, open problems and lost runs, the
// chosen target's health and the triggers due next. Each part reads on its own, so one failing read leaves the rest.
import type { LostRunBlock } from '@sqlstack/dagnet-ui/queue';
import type { Run } from '@sqlstack/dagnet-ui/runs';
import type { RunListingWire } from '@sqlstack/dagnet-ui/run-wire';
import { toRun } from '@sqlstack/dagnet-ui/run-wire';
import type { Trigger } from '@sqlstack/dagnet-ui/triggers';
import { read } from '$lib/runs';

type Scope = { locationId: string; target: string };

/** The newest runs Overview looks through. */
const RUNS = 200;
/** How far back a failed run still shows. */
export const FAILED_WINDOW_MS = 24 * 3600_000;
/** How many of each list Overview shows. */
export const SHOWN = 8;

const ACTIVE = new Set(['queued', 'launched', 'running', 'unresponsive']);
const FAILED = new Set(['failed', 'blocked']);

/** Top-level runs only: a group's members show on its own page. */
export async function readRunsAttention(scope: Scope, now: number): Promise<{ running: Run[]; failed: Run[] }> {
	const listing = await read<RunListingWire>(`/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}/runs?limit=${RUNS}`);
	const runs = listing.runs.filter((r) => !r.parent_run_id).map((r) => toRun(r, scope.locationId, 0));
	return {
		running: runs.filter((r) => ACTIVE.has(r.status)),
		failed: runs.filter((r) => FAILED.has(r.status) && now - Date.parse(r.endedAt ?? r.queuedAt) <= FAILED_WINDOW_MS)
	};
}

/** Running triggers by when they are next due, soonest first; a paused or undue trigger has no next time. */
export const nextDue = (triggers: readonly Trigger[]) =>
	triggers.filter((t) => t.state === 'running' && t.nextDueAt).sort((a, b) => (a.nextDueAt ?? '').localeCompare(b.nextDueAt ?? ''));

export const lostRunCount = (blocks: readonly LostRunBlock[] | undefined) => new Set((blocks ?? []).map((b) => b.runId)).size;
