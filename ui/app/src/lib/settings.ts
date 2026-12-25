// What the Roles and Audit log pages read of `dgn server`: a target's roles, who holds them, and the security audit log.
import type { components } from '@sqlstack/dagnet-ui/schema';
import type { RoleDefinition } from '@sqlstack/dagnet-ui/access';
import { auditMatches, toAuditEntry, type AuditEntry, type AuditQuery } from '@sqlstack/dagnet-ui/audit';
import { toRoleAssignments } from '@sqlstack/dagnet-ui/people';
import { roleDetailOf, toRoleDefinition, type RoleDetail } from '@sqlstack/dagnet-ui/roles';
import type { Action } from '$lib/permissions';
import { read, readAt } from '$lib/runs';

type Wire = components['schemas'];
type Scope = { locationId: string; target: string };

/** What each built-in role is for; the server owns their actions. */
const BUILT_IN: Record<string, string> = {
	viewer: 'Sees runs, jobs, triggers, checks and nodes.',
	operator: 'Runs jobs, cancels and reruns runs, and pauses or resumes triggers.',
	developer: 'Everything an operator does, plus ad-hoc runs and named snapshots.',
	admin: 'Every action, including people, roles and the audit log.'
};
const describe = (role: string) => BUILT_IN[role] ?? '';

/** The `<location>:<target>` key assignments are scoped by. */
export const locationKey = (scope: Scope) => `${scope.locationId}:${scope.target}`;

const overviews = (scope: Scope) =>
	readAt<Wire['RoleOverview_RoleOverviewGrant_Action'][]>(`/api/admin/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}/roles`);

export async function listRoles(scope: Scope): Promise<RoleDefinition<Action>[]> {
	return (await overviews(scope)).map((role) => toRoleDefinition(role, describe));
}

/** One role and who holds it on this target; null when the target has no such role. People and service accounts the person may not list read as none. */
export async function readRole(scope: Scope, name: string): Promise<RoleDetail<Action> | null> {
	const [roles, holdings, people, services] = await Promise.all([
		overviews(scope),
		readAt<Wire['RoleHoldings']>('/api/admin/roles'),
		readAt<Wire['PersonSummary'][]>('/api/admin/people').catch(() => []),
		readAt<{ name: string }[]>('/api/admin/service-accounts').catch(() => [])
	]);
	const role = roles.find((r) => r.key === name);
	return role ? roleDetailOf(role, toRoleAssignments(holdings, people, new Set(services.map((s) => s.name))), locationKey(scope), describe) : null;
}

/** Audit events read a page at a time. */
const AUDIT_PAGE = 100;
/** How many pages one listing reads at most while looking for matches. */
const AUDIT_PAGES = 10;

/** Matching entries, newest first, reading at most `AUDIT_PAGES` server pages to find `limit` of them. */
export async function listAuditEntries(query: AuditQuery = {}): Promise<AuditEntry[]> {
	const limit = query.limit ?? 100;
	const found: AuditEntry[] = [];
	let before = Number.MAX_SAFE_INTEGER;
	for (let page = 0; page < AUDIT_PAGES && found.length < limit; page++) {
		const events = await read<Wire['SecurityAuditEvent'][]>(`/audit?before=${before}&limit=${AUDIT_PAGE}`);
		found.push(...events.map((event) => toAuditEntry(event)).filter((entry) => auditMatches(entry, query)));
		if (events.length < AUDIT_PAGE) break;
		before = events[events.length - 1].storage_id;
	}
	return found.slice(0, limit);
}
