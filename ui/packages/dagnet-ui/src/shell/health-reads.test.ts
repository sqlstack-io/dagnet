import { afterEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '../api-errors';
import { anonymousHealth, type HealthReportWire } from './health-reads';

const report: HealthReportWire = {
	status: 'unavailable',
	checked_at: '2026-01-05T10:00:00Z',
	retry_seconds: 5,
	server: { version: '1.2.3', started_at: '2026-01-05T09:00:00Z', uptime_seconds: 3600 },
	components: [
		{ component: 'control_database', name: 'Control database', status: 'unavailable', since: '2026-01-05T09:58:00Z', reason: 'connection refused', case: 'unreachable', last_failure: '2026-01-05T09:59:55Z' },
		{ component: 'location', name: 'orders', location_id: 'loc-1', status: 'healthy', last_success: '2026-01-05T09:59:50Z' }
	]
};

const serve = (status: number, body: unknown) => vi.stubGlobal('fetch', vi.fn(async () => new Response(JSON.stringify(body), { status })));

afterEach(() => vi.unstubAllGlobals());

describe('readHealth without a session', () => {
	it('reads the report a 503 carries, in the shape the views take', async () => {
		serve(503, report);
		const health = await anonymousHealth().readHealth();
		expect(health.status).toBe('unavailable');
		expect(health.retrySeconds).toBe(5);
		expect(health.leaseAgeMs).toBeUndefined();
		expect(health.server).toEqual({ version: '1.2.3', startedAt: '2026-01-05T09:00:00Z', uptimeSeconds: 3600 });
		expect(health.components).toEqual([
			{ component: 'control_database', name: 'Control database', locationId: null, status: 'unavailable', since: '2026-01-05T09:58:00Z', reason: 'connection refused', case: 'unreachable', lastSuccess: null, lastFailure: '2026-01-05T09:59:55Z' },
			{ component: 'location', name: 'orders', locationId: 'loc-1', status: 'healthy', since: null, reason: null, case: null, lastSuccess: '2026-01-05T09:59:50Z', lastFailure: null }
		]);
	});

	it.each([
		['a 503 from something in front of the server', 503, { error: 'bad gateway' }],
		['a server without the route', 404, {}]
	])('refuses %s with its status', async (_, status, body) => {
		serve(status, body);
		const failure = await anonymousHealth().readHealth().catch((error: unknown) => error);
		expect(failure).toBeInstanceOf(ApiError);
		expect((failure as ApiError).status).toBe(status);
	});

	it('reads the report only: details need a session', () => {
		const client = anonymousHealth();
		expect(client.supports('readHealth')).toBe(true);
		expect(client.supports('readHealthDetails')).toBe(false);
	});
});
