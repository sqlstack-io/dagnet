import { withServerStatus, type TestNode } from './fixtures/nodes';
import { describe, expect, it } from 'vitest';
import type { CatalogNode } from '../catalog/types';
import { cardData, folderOf, groupCard, managedLoaders } from './catalog-graph';

function node(key: string, path: string, upstream: string[] = [], extra: Partial<TestNode> = {}): CatalogNode {
	const kind = key.startsWith('source:') ? 'source' : key.startsWith('seed:') ? 'seed' : 'table';
	return withServerStatus({ key, kind, path, upstream, group: null, stale: [], lastOutcome: null, lastBuild: { builtAt: '2026-11-07T06:00:00Z' }, ...extra } as CatalogNode);
}

describe('lineage folders', () => {
	it('keeps materialization, tags and job job concurrency limits together on a card', () => {
		const orders = node('model:orders', 'sql/models/orders.sql');
		expect(cardData({ ...orders, kindLine: 'incremental · merge', tags: ['daily'], jobConcurrencyLimits: ['bulk'] })).toMatchObject({ kind: 'incremental · merge', tags: ['daily'], jobConcurrencyLimits: ['bulk'] });
	});

	it("puts a node in the folder its host gives it, and lets a declared group win", () => {
		expect([
			folderOf(node('model:dim_orders', 'sql/models/marts/core/dim_orders.sql', [], { folder: 'marts/core' })),
			folderOf(node('asset:score', 'shop/score.py', [], { kind: 'asset', folder: 'shop' })),
			folderOf(node('model:stg_orders', 'sql/models/staging/stg_orders.sql', [], { folder: 'staging', group: 'shop' }))
		]).toEqual(['marts/core', 'shop', 'shop']);
	});
});

describe('a card while its job runs', () => {
	it('shows the node’s state in the active run, which outranks its last build and whether it was stale', () => {
		const stale = node('seed:order_types', 'seeds/order_types.csv', [], { lastOutcome: 'success', lastBuild: { builtAt: '2026-11-01T00:00:00Z' }, stale: [{ reason: 'behind' } as never] });
		expect(cardData(stale)).toMatchObject({ status: 'ok', stale: 'behind', live: false });
		expect(cardData({ ...stale, liveStatus: 'run' })).toMatchObject({ status: 'run', stale: undefined, live: true });
		expect(cardData({ ...stale, liveStatus: 'fail' })).toMatchObject({ status: 'fail', live: true });
	});
});

describe('a folder card while its run goes on', () => {
	it('counts every node the run holds, the ones a stopped job never ran too', () => {
		const run = (key: string, liveStatus: CatalogNode['liveStatus']) => ({ ...node(key, `sql/models/marts/${key}.sql`), liveStatus });
		const card = groupCard('marts', [run('model:orders', 'ok'), run('model:customers', 'notrun'), run('model:payments', 'notrun'), run('model:refunds', 'wait')]);
		expect(card).toMatchObject({ count: 4, ok: 1, notRun: 2, waiting: 1, running: 0, failed: 0, skipped: 0 });
	});
});

describe('managed loaders', () => {
	it("are the loader nodes among a source's upstream, never another kind it reads", () => {
		const nodes = [
			node('loader:raw_orders', 'python/nodes/loaders/raw_orders.py', [], { kind: 'loader' }),
			node('asset:orders_feed', 'python/nodes/feeds/orders_feed.py', [], { kind: 'asset' }),
			node('source:raw_orders', 'sql/sources/shop.yml', ['loader:raw_orders', 'asset:orders_feed'], { kind: 'source' }),
			node('source:raw_refunds', 'sql/sources/shop.yml', ['asset:orders_feed'], { kind: 'source' }),
			node('model:orders', 'sql/models/marts/orders.sql', ['source:raw_orders', 'loader:raw_orders'])
		];
		expect(managedLoaders(nodes)).toEqual(new Map([['source:raw_orders', ['loader:raw_orders']]]));
	});
});
