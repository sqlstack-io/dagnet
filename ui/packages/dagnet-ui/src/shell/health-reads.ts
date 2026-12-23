import { ApiError } from '../api-errors';
import type { HealthComponent, HealthComponentDetails, ServerHealth } from '../health';

/** `GET /api/health` as the server writes it. */
export type HealthReportWire = {
	lease_age_ms?: number | null;
	status: ServerHealth['status'];
	checked_at: string;
	retry_seconds: number;
	server: { version: string; started_at: string; uptime_seconds: number };
	components: {
		component: HealthComponent['component'];
		name: string;
		location_id?: string | null;
		status: HealthComponent['status'];
		since?: string | null;
		reason?: string | null;
		case?: HealthComponent['case'];
		last_success?: string | null;
		last_failure?: string | null;
	}[];
};

/** The server's health report in the UI's shape. */
export function toServerHealth(wire: HealthReportWire): ServerHealth {
	return {
		leaseAgeMs: wire.lease_age_ms ?? undefined,
		status: wire.status,
		checkedAt: wire.checked_at,
		retrySeconds: wire.retry_seconds,
		server: { version: wire.server.version, startedAt: wire.server.started_at, uptimeSeconds: wire.server.uptime_seconds },
		components: wire.components.map((c) => ({
			component: c.component,
			name: c.name,
			locationId: c.location_id ?? null,
			status: c.status,
			since: c.since ?? null,
			reason: c.reason ?? null,
			case: c.case ?? null,
			lastSuccess: c.last_success ?? null,
			lastFailure: c.last_failure ?? null
		}))
	};
}

/**
 * Health as a page without a session reads it: the report anyone may read, and no details, which
 * only a signed-in administrator's client reads.
 */
export function anonymousHealth(baseUrl = '') {
	return {
		supports: (method: 'readHealth' | 'readHealthDetails'): boolean => method === 'readHealth',
		/** A 503 carries the same report: the server answers, and says which part isn't working. */
		async readHealth(): Promise<ServerHealth> {
			const response = await fetch(`${baseUrl}/api/health`, { credentials: 'same-origin' });
			const report: HealthReportWire | null = response.ok || response.status === 503 ? await response.json().catch(() => null) : null;
			if (!report?.components) throw new ApiError(`${response.status} ${response.statusText}`, response.status);
			return toServerHealth(report);
		},
		async readHealthDetails(): Promise<HealthComponentDetails[]> {
			throw new ApiError('Health details need a session', 401);
		}
	};
}
