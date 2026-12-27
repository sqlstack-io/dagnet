import type { Principal } from './principal';

export type AssignmentScope = { locationId: string | null };
export type AuditOutcome = 'allowed' | 'denied';
export type AuditEntry = {
	id: string;
	at: string;
	actor: Principal;
	/** A capability, or a recorded event such as `token.issued`; a denial carries the refused capability. */
	action: string;
	outcome: AuditOutcome;
	scope: AssignmentScope & { subject: string | null };
	/** Role that granted the action, or for denials null. */
	grantingRole: string | null;
	/** Denials: the decision ID returned in the permission error, for the access checker. */
	decisionId: string | null;
	evidenceRead: boolean;
	summary: string;
	before: string | null;
	after: string | null;
	ip: string;
	requestId: string;
};

export type AuditQuery = {
	actor?: string;
	action?: string;
	outcome?: AuditOutcome;
	evidenceOnly?: boolean;
	limit?: number;
};

/** The fields of a recorded security event these read, as every host's server sends them. */
export type AuditEventWire = {
	event_id: string;
	occurred_at: string;
	actor: string;
	actor_kind?: string | null;
	actor_name?: string | null;
	action: string;
	granting_role: string;
	scope_json: unknown;
	before_json: unknown;
	after_json: unknown;
	ip_address?: string | null;
	request_id: string;
};

/** What an allowed action did, in words, from the fields the server records with it; empty when nothing reads better than the raw change. */
export type AuditSummary = (action: string, after: Record<string, unknown>) => string;

const DENIED = 'authorization.denied';

export function fieldsOf(value: unknown): Record<string, unknown> {
	return value && typeof value === 'object' && !Array.isArray(value) ? (value as Record<string, unknown>) : {};
}

export function textOf(value: unknown): string | null {
	return typeof value === 'string' && value !== '' ? value : null;
}

function jsonText(value: unknown): string | null {
	return value === null || value === undefined ? null : JSON.stringify(value);
}

/** The scope's location as `<location>:<target>` when it names a target, and its remaining fields as the subject. */
function scopeOf(scope: Record<string, unknown>): AuditEntry['scope'] {
	const { location_id: location, target, action: _action, kind: _kind, ...rest } = scope;
	const locationId = textOf(location);
	const subject = Object.entries(rest)
		.filter(([, value]) => value !== null && !(Array.isArray(value) && value.length === 0))
		.map(([key, value]) => `${key}=${typeof value === 'string' ? value : JSON.stringify(value)}`)
		.join(' ');
	return { locationId: locationId && textOf(target) ? `${locationId}:${target as string}` : locationId, subject: subject || null };
}

/** What an allowed action did: a requested republish, or the run it names; empty otherwise. A host words its own work kinds first and falls back to this. */
export function defaultSummary(action: string, after: Record<string, unknown>): string {
	const work = fieldsOf(after.work);
	if (action === 'location.work_requested' && textOf(work.kind) === 'republish') return `Republish requested by ${textOf(work.requested_by) ?? 'unknown'}: ${textOf(after.reason) ?? ''}`;
	const run = textOf(after.run_id);
	return run ? `Run ${run.slice(0, 8)}${after.found === false ? ', not found' : ''}` : '';
}

/** A denial is listed under the action it refused, with its decision ID and reason; `summarise` words what an allowed action did. */
export function toAuditEntry(wire: AuditEventWire, summarise: AuditSummary = defaultSummary): AuditEntry {
	const denied = wire.action === DENIED;
	const scope = fieldsOf(wire.scope_json);
	const after = fieldsOf(wire.after_json);
	const name = wire.actor_name ?? wire.actor;
	return {
		id: wire.event_id,
		at: wire.occurred_at,
		actor: { kind: wire.actor_kind === 'service' ? 'service' : wire.actor_name ? 'user' : 'system', name, displayName: name },
		action: denied ? (textOf(scope.action) ?? DENIED) : wire.action,
		outcome: denied ? 'denied' : 'allowed',
		scope: scopeOf(scope),
		grantingRole: denied ? null : wire.granting_role,
		decisionId: denied ? textOf(after.decision_id) : null,
		evidenceRead: wire.action === 'evidence.read',
		summary: denied ? (textOf(after.reason) ?? '') : summarise(wire.action, after),
		before: jsonText(wire.before_json),
		after: denied ? null : jsonText(wire.after_json),
		ip: wire.ip_address ?? '',
		requestId: wire.request_id
	};
}

export function auditMatches(entry: AuditEntry, query: AuditQuery): boolean {
	return (
		(!query.actor || entry.actor.name === query.actor) &&
		(!query.action || entry.action === query.action) &&
		(!query.outcome || entry.outcome === query.outcome) &&
		(!query.evidenceOnly || entry.evidenceRead)
	);
}
