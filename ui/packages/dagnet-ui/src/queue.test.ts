import { describe, expect, it } from 'vitest';
import { describeNodeWaits, describeWait, nodeWaitTechnical, toLostRunBlock, waitTechnical, type QueueWait } from './queue';

const text = (w: QueueWait) => describeWait(w).map((p) => p.text).join('');

describe('why a queued run waits', () => {
	it('words queue waits as facts, keeping the scheduler’s wording for the tooltip', () => {
		expect(text({ kind: 'job_concurrency_limit_full', jobConcurrencyLimit: 'api_heavy', holders: ['run-1'] } as QueueWait)).toBe('api_heavy limit reached · run 1');
		expect(waitTechnical({ kind: 'job_concurrency_limit_full', jobConcurrencyLimit: 'api_heavy', holders: ['run-1'] } as QueueWait)).toBe('job concurrency limit api_heavy full, slots held by run-1');
		expect(text({ kind: 'earlier_run', runId: 'run-2', jobConcurrencyLimit: 'api_heavy' } as QueueWait)).toBe('Behind run 2 · api_heavy limit');
		expect(text({ kind: 'job_running', runId: 'run-3' } as QueueWait)).toBe('Job running · run 3');
		expect(text({ kind: 'upstream_job', runId: 'run-4', jobKey: 'orders', attempt: null } as QueueWait)).toBe('After orders');
		expect(text({ kind: 'group_parent', runId: 'run-5' } as QueueWait)).toBe('Job group run 5 not started');
	});

	it('words a local database file wait, naming a holder or an earlier run only in the same target', () => {
		const file = '/srv/orders/state.db';
		expect(text({ kind: 'database_file', file, holders: ['run-6'] })).toBe('Waiting for /srv/orders/state.db · run 6');
		expect(describeWait({ kind: 'database_file', file, holders: ['run-6'] }).find((p) => p.href)?.href).toBe('/runs/run-6');
		expect(text({ kind: 'database_file', file, holders: [] })).toBe('Waiting for /srv/orders/state.db · in use by another target');
		expect(text({ kind: 'earlier_file_run', runId: 'run-7', file })).toBe('Behind run 7 · /srv/orders/state.db');
		expect(text({ kind: 'earlier_file_run', runId: null, file })).toBe('Behind a run in another target · /srv/orders/state.db');
		expect(waitTechnical({ kind: 'database_file', file, holders: [] })).toBe('database file /srv/orders/state.db open in another target; one process opens it at a time');
	});

	it('words a started run’s node waits with each holder and its job, never naming a run elsewhere', () => {
		const waits = [
			{ nodeKey: 'asset:orders', runId: 'run-7f3a', jobKey: 'orders_refresh_job' },
			{ nodeKey: 'asset:returns', runId: 'run-9c1e', jobKey: null },
			{ nodeKey: 'asset:customers', runId: null }
		];
		expect(describeNodeWaits(waits).map((p) => p.text).join('')).toBe('Waiting for asset:orders (run 7f3a, orders_refresh_job), asset:returns (run 9c1e), asset:customers (a run elsewhere)');
		expect(describeNodeWaits(waits).filter((p) => p.href).map((p) => p.href)).toEqual(['/catalog/asset:orders', '/runs/run-7f3a', '/catalog/asset:returns', '/runs/run-9c1e', '/catalog/asset:customers']);
		expect(nodeWaitTechnical(waits)).toBe('write claim on asset:orders held by run-7f3a (job orders_refresh_job)\nwrite claim on asset:returns held by run-9c1e\nwrite claim on asset:customers held by another location or target');
	});
	it('shows elapsed capacity wait without inventing a write holder', () => {
		const wait = { nodeKey: 'asset:orders', kind: 'capacity_busy' as const, runId: null, requestedAt: '2026-12-25T10:00:00Z' };
		const parts = describeNodeWaits([wait], Date.parse('2026-12-25T10:01:12Z'));
		expect(parts.map((p) => p.text).join('')).toBe('Waiting for asset:orders (capacity busy for 1m 12s)');
		expect(parts.filter((p) => p.href).map((p) => p.href)).toEqual(['/catalog/asset:orders']);
	});
});

describe("a lost run's block", () => {
	const wire = { run_id: 'r1', node_keys: ['asset:orders'], lost_at: '2026-12-25T10:00:00Z', clears_at: '2026-12-25T11:00:00Z' };
	it('carries the writer its host reported, and null when it reported none', () => {
		expect(toLostRunBlock({ ...wire, writer: 'etl_loader' })).toEqual({ runId: 'r1', nodeKeys: ['asset:orders'], lostAt: '2026-12-25T10:00:00Z', clearsAt: '2026-12-25T11:00:00Z', writer: 'etl_loader' });
		expect(toLostRunBlock(wire).writer).toBeNull();
		expect(toLostRunBlock({ ...wire, writer: null }).writer).toBeNull();
	});
});
