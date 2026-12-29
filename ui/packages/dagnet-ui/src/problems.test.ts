import { describe, expect, it } from 'vitest';
import { calendarNotice, problemsAt, toProblems, type PlatformProblemsWire } from './problems';

const A = '01a2a893-e87f-75e3-9476-e98fede868b4';
const B = '01a2a893-e87f-75e3-9476-e98fede868b5';
const NOW = Date.parse('2026-12-25T05:00:00Z');

const none: PlatformProblemsWire = { scheduler_leader: true, broken_locations: [], overdue_ticks: [] };
const tick = (location_id: string, name: string, scheduled_for: string, tier: 'stops_runs' | 'needs_attention' = 'needs_attention') => ({
	location_id,
	location_name: location_id === A ? 'shop' : 'warehouse',
	target: 'local',
	name,
	scheduled_for,
	tier,
	trigger_id: `trigger-${name}`
});

describe('calendarNotice', () => {
	const date = '2026-12-25T06:00:00Z';
	const calendar = { ...tick(A, 'orders', ''), generation: 8, refresh_at: date, evaluated_through: date };
	it('distinguishes a disconnected location from one checking for more times', () => {
		const pending = { ...calendar, pending_since: date };
		expect(calendarNotice(pending, NOW).detail).toContain('Reconnect');
		expect(calendarNotice({ ...pending, recent_heartbeat: date }, NOW)).toMatchObject({ warning: true, detail: 'The location is checking for new times.' });
	});
	it('keeps a failed renewal visible even with a scheduled run', () => {
		const scheduled = { ...calendar, next_due_at: date, horizon_end: date };
		expect(calendarNotice(scheduled, NOW).warning).toBe(false);
		const failed = calendarNotice({ ...scheduled, failure: 'unsupported', retry_at: date }, NOW);
		expect(failed.warning).toBe(true);
		expect(failed.title).toContain('failed for v8');
		expect(failed.detail).toMatch(/Upgrade.*Next retry/);
		const retry = { ...scheduled, failure: 'unsupported', retry_at: date } as const;
		expect(calendarNotice(retry, Date.parse(date) - 9700).detail).toContain('Next retry in 10s');
		expect(calendarNotice(retry, Date.parse(date)).detail).not.toContain('Next retry');
	});
});

describe('toProblems', () => {
	it('lists nothing while the scheduler runs and nothing is wrong', () => {
		expect(toProblems(none, NOW)).toEqual([]);
	});
	it('distinguishes a low calendar from an exhausted or empty one, independently of refresh time', () => {
		const calendar = { ...tick(A, 'orders', ''), refresh_at: '2026-12-25T04:00:00Z', horizon_end: '2026-12-25T05:00:00Z' };
		const low = { ...none, low_calendars: [calendar] };
		expect(toProblems(low, NOW - 1)[0].message).toContain('running low');
		expect(toProblems(low, NOW)[0].message).toContain('out of times');
		expect(toProblems({ ...none, low_calendars: [{ ...calendar, horizon_end: null }] }, NOW)[0].message).toContain('out of times');
	});

	it('reports a missing scheduler leader as a server-wide critical problem that does not stop runs', () => {
		const [row] = toProblems({ ...none, scheduler_leader: false, scheduler_lease_expires_at: '2026-12-25T04:59:00Z' }, NOW);
		expect(row).toMatchObject({ id: 'scheduler', severity: 'critical', stopsRuns: false, locationKey: null, occurredAt: '2026-12-25T04:59:00Z' });
	});

	it('groups late schedules per location target, naming the oldest, and takes its tier', () => {
		const rows = toProblems(
			{
				...none,
				overdue_ticks: [
					tick(A, 'hourly', '2026-12-25T04:00:00Z'),
					tick(B, 'nightly', '2026-12-25T03:00:00Z', 'stops_runs'),
					tick(A, 'inventory_job', '2026-12-25T03:45:00Z', 'stops_runs')
				]
			},
			NOW
		);
		expect(rows.map((r) => [r.id, r.message, r.severity, r.members])).toEqual([
			[`late:${A}:local`, '2 schedules in shop · local are late, starting with inventory_job.', 'critical', ['trigger-hourly', 'trigger-inventory_job']],
			[`late:${B}:local`, 'nightly in warehouse · local is late.', 'critical', ['trigger-nightly']]
		]);
	});

	it('keeps skipped events without a location as one server-wide row', () => {
		const event = { event_id: 'e1', event_type: 'run_failed', reason: 'unknown field', skipped_at: '2026-12-25T04:00:00Z', storage_id: 7, tier: 'needs_attention' as const };
		const [row] = toProblems({ ...none, skipped_events: [event, { ...event, event_id: 'e2', storage_id: 3, skipped_at: '2026-12-25T03:00:00Z' }] }, NOW);
		expect(row).toMatchObject({ id: 'unread:server', locationKey: null, severity: 'warning', members: ['3', '7'] });
		expect(row.message).toBe('2 stored events, starting with a run_failed event, can’t be read by this release, so webhooks and platform sensors skipped them and carried on: unknown field.');
	});

	it('names the first ten dropped calendar times and counts the rest', () => {
		const times = Array.from({ length: 12 }, (_, i) => `2026-12-${String(i + 10).padStart(2, '0')}`);
		const [row] = toProblems({ ...none, dropped_calendar_times: [{ dropped_at: '2026-12-25T04:00:00Z', location_id: A, location_name: 'shop', name: 'holidays', target: 'local', tier: 'needs_attention', times, trigger_id: 't' }] }, NOW);
		expect(row.message).toContain(`won’t tick ${times.slice(0, 10).join(', ')} and 2 more:`);
	});
});

describe('problemsAt', () => {
	it('keeps one target’s problems and the server-wide ones', () => {
		const rows = toProblems({ ...none, scheduler_leader: false, overdue_ticks: [tick(A, 'hourly', '2026-12-25T04:00:00Z'), tick(B, 'nightly', '2026-12-25T03:00:00Z')] }, NOW);
		expect(problemsAt(rows, `${A}:local`).map((r) => r.id)).toEqual(['scheduler', `late:${A}:local`]);
	});
});
