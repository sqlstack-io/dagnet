import { describe, expect, it } from 'vitest';
import { jobRefreshText } from './plan';

describe('what refreshes a held-back node', () => {
	it("says the named job's next run, its sensor, or that it is paused", () => {
		const now = Date.parse('2026-01-01T00:00:00Z');
		type Kind = 'schedule' | 'sensor';
		const trigger = (jobKey: string, state: 'running' | 'paused', nextDueAt: string | null, type: Kind = 'schedule') => ({ jobKey, type, state, nextDueAt });
		// A group's schedule says nothing about a job whose own trigger is paused; the plan names the group itself when it matters.
		expect(jobRefreshText('finance_daily', [trigger('finance_daily', 'paused', '2026-01-01T05:00:00Z'), trigger('nightly', 'running', '2026-01-01T02:00:00Z')], now)).toBe('job finance_daily is paused');
		expect(jobRefreshText('nightly', [trigger('nightly', 'running', '2026-01-01T02:00:00Z'), trigger('nightly', 'running', '2026-01-01T05:00:00Z')], now)).toBe('job nightly · next run in 2h');
		// While no server runs the scheduler, neither a schedule nor a sensor starts the job, so it shows no countdown.
		expect(jobRefreshText('nightly', [trigger('nightly', 'running', '2026-01-01T02:00:00Z')], now, true)).toBe('job nightly · scheduler stopped');
		expect(jobRefreshText('finance_daily', [trigger('finance_daily', 'running', null, 'sensor')], now, true)).toBe('job finance_daily · scheduler stopped');
		// A paused job stays paused whether or not the scheduler runs.
		expect(jobRefreshText('finance_daily', [trigger('finance_daily', 'paused', '2026-01-01T05:00:00Z')], now, true)).toBe('job finance_daily is paused');
		expect(jobRefreshText('finance_daily', [trigger('finance_daily', 'paused', null), trigger('finance_daily', 'running', null, 'sensor')], now)).toBe('job finance_daily · on sensor');
		// A running schedule with no next run, such as a finished calendar, is not a sensor.
		expect(jobRefreshText('finance_daily', [trigger('finance_daily', 'running', null)], now)).toBe('job finance_daily');
		expect(jobRefreshText('crm', [trigger('finance_daily', 'running', '2026-01-01T05:00:00Z')], now)).toBe('job crm');
	});
});
