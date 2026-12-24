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
