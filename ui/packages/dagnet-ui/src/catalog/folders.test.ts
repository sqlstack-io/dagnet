import { describe, expect, it } from 'vitest';
import { buildGroups, cappedFolders, sortFolders, withJobConcurrencyLimits } from './folders';
import type { CatalogNode, GroupStatus } from './types';

const folder = (group: string, total: number, failed = 0, changed = 0, behind = 0): GroupStatus => ({ group, total, current: total - failed - changed, changed, behind, failed });

describe('build status by folder', () => {
	const asset = (key: string, folder = 'python/nodes') => ({ key, folder, kind: 'asset', status: 'current' } as CatalogNode);

	it('skips common directories, retaining nodes directly under the common parent', () => {
		const nodes = [asset('orders', 'python/nodes/marts/core'), asset('feed', 'python/nodes/ingest'), asset('returns')];
		expect(buildGroups(nodes).byKey).toEqual(new Map([['orders', 'marts'], ['feed', 'ingest'], ['returns', '.']]));
		const mixed = buildGroups([
			...nodes, { ...asset('items', 'marts'), status: 'failed' },
			{ ...asset('input', 'python/raw'), kind: 'source' }
		]);
		expect(mixed.groups).toEqual([folder('marts', 1, 1), folder('python', 1), folder('python/ingest', 1), folder('python/marts', 1)]);
	});

	it('counts overlapping selections once per node before falling back to kind and a single summary', () => {
		const nodes = [asset('orders'), asset('feed')];
		const limited = withJobConcurrencyLimits(nodes, [{ selection: ['feed', 'orders'], job_concurrency_limits: [{ job_concurrency_limit: 'nightly' }] }, { selection: ['orders'], job_concurrency_limits: [{ job_concurrency_limit: 'bulk' }, { job_concurrency_limit: 'nightly' }] }]);
		expect(buildGroups(limited)).toMatchObject({ by: 'Job concurrency limits', groups: [folder('bulk, nightly', 1), folder('nightly', 1)] });
		expect(buildGroups([...nodes, { ...asset('valid'), kind: 'check' }])).toMatchObject({ by: 'Kind', groups: [folder('asset', 2), folder('check', 1)] });
		expect(buildGroups(nodes).groups).toEqual([folder('asset', 2)]);
	});

	it('sorts by failed, then changed, then behind, then size, then name', () => {
		const sorted = sortFolders([folder('orders', 5), folder('customers', 9), folder('inventory', 3, 0, 0, 2), folder('billing', 4, 0, 1), folder('returns', 2, 1), folder('alpha', 9)]);
		expect(sorted.map((g) => g.group)).toEqual(['returns', 'billing', 'inventory', 'alpha', 'customers', 'orders']);
	});

	it('shows at most eight folders, most urgent first, however many need attention', () => {
		const calm = Array.from({ length: 12 }, (_, i) => folder(`calm_${String(i).padStart(2, '0')}`, 20 - i));
		const attention = Array.from({ length: 10 }, (_, i) => folder(`busy_${i}`, 1, 0, 0, 1));
		expect(cappedFolders(calm).rows.map((g) => g.group)).toEqual(calm.slice(0, 8).map((g) => g.group));
		const mixed = cappedFolders([...calm, ...attention]);
		expect(mixed.rows).toHaveLength(8);
		expect(mixed.rows.every((g) => g.behind)).toBe(true);
		expect([mixed.total, mixed.attention]).toEqual([22, 10]);
		expect(cappedFolders(calm.slice(0, 3))).toMatchObject({ total: 3, attention: 0 });
	});
});
