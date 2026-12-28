// Runs the Plan page asked for and opened before the server answered. The run page shows each as starting
// until the server has the run, or shows the server's refusal with the way back to the plan.

import { SvelteMap } from 'svelte/reactivity';

export type Launch = {
	/** What starts, as the card names it: `run` or `group run`. */
	what: string;
	/** When Run was pressed, in ms since the epoch. */
	at: number;
	/** The Plan page it was started from. */
	back: string;
	/** Whether the server took the run: the run page then reads it, and shows what that read finds. */
	started: boolean;
	/** A waiting run the server joined instead of creating the requested run. */
	joined?: string;
	/** The server's refusal, once it refused. */
	error: string | null;
};

/** Launches by run ID. One leaves once its run page has the run, or once the reader goes back to the plan. */
export const launches = new SvelteMap<string, Launch>();

/** How long after Run was pressed a run the server can't read yet is taken to be starting, not missing. */
export const STARTING_FOR_MS = 30_000;
/** When each run launched from this page was asked for, kept after its launch card goes, for `startingNow`. */
const launchedAt = new Map<string, number>();

/** Whether run `id` was launched from this page within `STARTING_FOR_MS`, so the server not having it yet means it is starting. */
export function startingNow(id: string, now: number = Date.now()): boolean {
	for (const [run, at] of launchedAt) if (now - at >= STARTING_FOR_MS) launchedAt.delete(run);
	return launchedAt.has(id);
}

/** Takes run `id` as just launched from this page, such as a rerun, so its page shows it starting until the server has it. */
export function noteLaunched(id: string, at: number = Date.now()): void {
	launchedAt.set(id, at);
}

/**
 * Holds `runId` as starting while `start` is under way; a refusal stays for its run page to show. `startedDespite`
 * tells an error of a run the server took, such as a failed read back, which is under way all the same.
 */
export function trackLaunch(runId: string, launch: Omit<Launch, 'started' | 'error'>, start: Promise<unknown>, startedDespite: (error: unknown) => boolean = () => false): void {
	launches.set(runId, { ...launch, started: false, error: null });
	noteLaunched(runId, launch.at);
	const settle = (settled: Pick<Launch, 'started' | 'error' | 'joined'>) => launches.has(runId) && launches.set(runId, { ...launch, ...settled });
	start.then(
		(answer) => {
			const id = answer && typeof answer === 'object' && 'run_id' in answer ? answer.run_id : null;
			settle({ started: true, error: null, joined: typeof id === 'string' && id !== runId ? id : undefined });
		},
		(e: unknown) => settle(startedDespite(e) ? { started: true, error: null } : { started: false, error: e instanceof Error ? e.message : String(e) })
	);
}
