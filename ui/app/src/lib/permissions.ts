// What each of `dgn server`'s actions allows, as the role and audit pages word it.
import type { components } from '@sqlstack/dagnet-ui/schema';

export type Action = components['schemas']['Action'];

type Permission = { label: string; description: string; risky: boolean };

/** Every action a role can grant; `risky` marks those that change data or administer the server. */
export const PERMISSIONS: Record<Action, Permission> = {
	view: { label: 'View', description: 'See runs, jobs, triggers, checks and nodes.', risky: false },
	'view.evidence': { label: 'View evidence', description: 'Read node errors, output and check evidence, which can hold data.', risky: false },
	'job.run': { label: 'Run jobs', description: 'Start a job now.', risky: true },
	'run.cancel': { label: 'Cancel runs', description: 'Cancel a run, or confirm a lost run stopped.', risky: true },
	'run.rerun': { label: 'Rerun', description: 'Rerun a run or retry a group member.', risky: true },
	'run.rewrite_history': { label: 'Rewrite history', description: 'Rebuild what earlier runs built.', risky: true },
	'run.prioritise': { label: 'Prioritise runs', description: 'Queue a run ahead of others.', risky: true },
	'run.vars': { label: 'Set run variables', description: 'Start a run with variables of its own.', risky: true },
	'run.janitor': { label: 'Run the janitor', description: 'Clean up what failed runs left behind.', risky: true },
	'trigger.toggle': { label: 'Pause triggers', description: 'Pause or resume a schedule or sensor.', risky: true },
	'sensor.reset_cursor': { label: 'Reset sensor cursors', description: 'Make a sensor read from a new position.', risky: true },
	'run.adhoc': { label: 'Ad-hoc runs', description: 'Build a selection outside any job.', risky: true },
	'location.republish': { label: 'Republish', description: 'Ask a location to publish its project again.', risky: true },
	'snapshot.publish': { label: 'Publish snapshots', description: 'Publish a project to a location.', risky: true },
	'sandbox_worker.connect': { label: 'Connect sandbox workers', description: 'Receive and execute runs for a location and target.', risky: true },
	'user.manage': { label: 'Manage people', description: 'Add, disable and enable people and service accounts.', risky: true },
	'role.assign': { label: 'Assign roles', description: 'Give and take away roles.', risky: true },
	'audit.view': { label: 'View the audit log', description: 'Read who did what, and every refusal.', risky: false }
};

export const permissionOf = (action: Action) => PERMISSIONS[action];

/** An audit entry's action in words: a permission's label, else the recorded name. */
export const auditActionLabel = (action: string) => PERMISSIONS[action as Action]?.label ?? action;
