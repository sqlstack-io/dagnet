import type { components } from './schema';
export const TICK_OUTCOMES = ['requested', 'skipped', 'covered', 'failed'] as const;
export type TickOutcome = (typeof TICK_OUTCOMES)[number];

export type Tick = {
	id: string;
	scheduledFor: string;
	evaluatedAt: string | null;
	outcome: TickOutcome;
	runId: string | null;
	coveredByRunId: string | null;
	/** The run a `skipped` tick yielded to, because the job's overlap is `skip`. */
	activeRunId: string | null;
	/** Evaluated after the grace period (scheduler down or behind). */
	lateBySeconds: number;
	/** Recorded during catch-up after downtime. */
	catchUp: boolean;
	/** The due times a catch-up tick folded into its one decision: how many it covers, its own included, and the first and last before its own. */
	missed: { count: number; firstAt: string; lastAt: string } | null;
};

export const tickOutcomeTone: Record<TickOutcome, string> = {
	requested: 'var(--sb-success)',
	skipped: 'var(--sb-text-faint)',
	covered: 'var(--sb-running)',
	failed: 'var(--sb-error)'
};

export const tickOutcomeText: Record<TickOutcome, string> = {
	requested: 'Run started',
	skipped: 'Skipped',
	covered: 'Merged',
	failed: 'Failed'
};

/** What each tick outcome means, with the scheduler's own name for debugging. */
export const tickOutcomeHelp: Record<TickOutcome, string> = {
	requested: 'It was due and started a run (requested)',
	skipped: 'It was due while a run of this job was still active, and the job’s overlap is skip (skipped)',
	covered: 'A run of this job was already waiting, so this one merged into it (covered)',
	failed: 'The scheduler couldn’t start a run for it (failed)'
};

export function toTick(wire: components['schemas']['TickRecord']): Tick {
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
