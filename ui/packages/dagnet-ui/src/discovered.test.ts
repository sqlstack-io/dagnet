import { describe, expect, it } from 'vitest';
import { toDiscoveredSet } from './discovered';

describe('toDiscoveredSet', () => {
	it('reads a set that never fetched as having no times, digest or error, and keeps each item node', () => {
		const set = toDiscoveredSet({
			name: 'regions',
			status: 'never',
			items: 0,
			tags: {},
			assets: ['orders_by_region'],
			nodes: [{ key: 'asset:orders_by_region[*]', asset: 'orders_by_region', step: '*', args: {} }]
		});
		expect(set).toEqual({
			name: 'regions',
			status: 'never',
			items: 0,
			fetchedAt: null,
			lastGoodAt: null,
			digest: null,
			error: null,
			checkEverySeconds: null,
			tags: {},
			assets: ['orders_by_region'],
			nodes: [{ key: 'asset:orders_by_region[*]', asset: 'orders_by_region', step: '*', args: {} }]
		});
	});

	it('renames a fetched set fields, as the facts panel reads them', () => {
		const set = toDiscoveredSet({ name: 'regions', status: 'failed', items: 3, fetched_at: '2026-12-25T01:00:00Z', last_good_at: '2026-12-24T01:00:00Z', digest: 'abc', error: 'timed out', check_every_seconds: 600, tags: { release: 'r1' }, assets: [], nodes: [] });
		expect(set).toMatchObject({ fetchedAt: '2026-12-25T01:00:00Z', lastGoodAt: '2026-12-24T01:00:00Z', digest: 'abc', error: 'timed out', checkEverySeconds: 600, tags: { release: 'r1' } });
	});
});
