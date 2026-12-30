import { describe, expect, it } from 'vitest';
import { instancesOf, jobConcurrencyCapWarningsOf, type CheckIn } from './location-detail';

const now = Date.parse('2026-11-08T12:00:00Z');
const at = (secondsAgo: number) => new Date(now - secondsAgo * 1000).toISOString();
const seen = (secondsAgo: number, health: CheckIn['report']['health'], session = 's-1'): CheckIn => ({ received_at: at(secondsAgo), report: { session_id: session, health } });
const SERVER = '00000000-0000-0000-0000-000000000000';

describe('jobConcurrencyCapWarningsOf', () => {
	it("reads the server's newest job concurrency cap warning, job by job", () => {
		const job = { job_key: 'close_of_business', kind: 'job_group', job_concurrency_limit: 'warehouse_heavy', amount: 3, cap: 1, message: 'group close_of_business takes 3 under job concurrency limit warehouse_heavy; this server caps it at 1, so it runs alone in that limit' };
		const older = seen(50, { kind: 'job_concurrency_limit_capped', jobs: [{ ...job, job_key: 'older' }] }, SERVER);
		const capped = seen(5, { kind: 'job_concurrency_limit_capped', jobs: [job] }, SERVER);
		expect(jobConcurrencyCapWarningsOf([capped, seen(10, { kind: 'heartbeat' }), older])).toEqual([{ jobKey: 'close_of_business', kind: 'job_group', jobConcurrencyLimit: 'warehouse_heavy', amount: 3, cap: 1, message: job.message }]);
		expect(jobConcurrencyCapWarningsOf([seen(10, { kind: 'heartbeat' }), seen(11, undefined)])).toEqual([]);
	});
});

describe('instancesOf', () => {
	it('lists each session once by its newest check-in, newest first, and stale after 90 seconds', () => {
		const observations = [seen(200, { kind: 'heartbeat' }, 'old'), seen(30, { kind: 'heartbeat' }), seen(95, { kind: 'heartbeat' }, 'old'), seen(5, undefined)];
		expect(instancesOf(observations, now).map((i) => [i.id, i.lastSeenAt, i.state])).toEqual([
			['s-1', at(5), 'live'],
			['old', at(95), 'stale']
		]);
	});

	it("doesn't count the server's job concurrency cap warning as a process", () => {
		const capped = seen(1, { kind: 'job_concurrency_limit_capped', jobs: [] }, SERVER);
		expect(instancesOf([capped, seen(30, { kind: 'heartbeat' })], now).map((i) => i.id)).toEqual(['s-1']);
	});
});
