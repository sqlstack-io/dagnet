import type { PoolUse } from '@sqlstack/dagnet-ui/runs';
import type { TriggerKind } from '@sqlstack/dagnet-ui/triggers';

export const triggerKindLabel: Record<TriggerKind, string> = {
	cron_schedule: 'Schedule',
	calendar_schedule: 'Calendar schedule',
	job_sensor: 'Job sensor',
	node_sensor: 'Asset sensor',
	check_sensor: 'Check sensor',
	platform_sensor: 'Problem sensor',
	polling_sensor: 'Polling sensor'
};

export const triggerKindHelp: Record<TriggerKind, string> = {
	cron_schedule: 'Runs at times set by a cron expression (cron_schedule)',
	calendar_schedule: 'Runs at times listed by a calendar, computed ahead of time (calendar_schedule)',
	job_sensor: 'Calls its function when another job finishes (job_sensor)',
	node_sensor: 'Calls its function when an asset is rebuilt or fails (node_sensor)',
	check_sensor: 'Calls its function when a check fails or warns in a run (check_sensor)',
	platform_sensor: 'Calls its function when a problem is recorded (platform_sensor)',
	polling_sensor: 'Calls its function every interval, which decides whether to start runs (polling_sensor)'
};

/** Why the toggles are off: `dgn server` doesn't change triggers yet. */
export const TRIGGER_CHANGES_REFUSED = 'dgn server cannot pause or turn on schedules and sensors yet';

const SHARED_SHOWN = 3;

/** A pool the job takes, in plain words, with the other jobs sharing it: the first few, then how many more. */
export function poolText(use: PoolUse): { text: string; detail: string | null; clamped: boolean; shared: string[]; more: number } {
	const shared = use.sharedWith.slice(0, SHARED_SHOWN);
	const more = use.sharedWith.length - shared.length;
	if (use.clamped) return { text: `Takes the whole ${use.pool} pool on this server`, detail: `capped at ${use.serverLimit}; the project asks for ${use.amount}`, clamped: true, shared, more };
	const capped = use.serverLimit < use.limit;
	return { text: `${use.pool}: takes ${use.amount} of ${use.serverLimit}`, detail: capped ? `capped on this server; the project allows ${use.limit}` : null, clamped: false, shared, more };
}
