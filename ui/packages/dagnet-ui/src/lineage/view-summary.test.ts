import { withServerStatus } from './fixtures/nodes';
import { describe, expect, it } from 'vitest';
import type { CatalogNode, StaleReason } from '../catalog/types';
import { shownNodes } from './folder-selection';
import { viewSummary } from './view-summary';

function node(key: string, kind: CatalogNode['kind'], path: string, stale: StaleReason['reason'][] = [], lastOutcome: CatalogNode['lastOutcome'] = null): CatalogNode {
	const reasons = stale.map((reason) => ({ reason, upstream: [], detail: '', since: '' }) as unknown as StaleReason);
	return withServerStatus({ key, kind, path, upstream: [], group: null, tags: [], stale: reasons, lastOutcome, lastBuild: null } as unknown as CatalogNode);
}

const nodes = [
	node('source:raw_orders', 'source', 'sources/shop.yml'),
	node('model:orders', 'table', 'sql/models/marts/orders.sql', ['changed', 'behind']),
	node('model:customers', 'table', 'sql/models/marts/customers.sql', ['behind']),
	node('model:order_view', 'view', 'sql/models/marts/order_view.sql', ['changed_upstream']),
	node('model:inventory', 'incremental', 'sql/models/stock/inventory.sql', [], 'failed')
];

/** SQLBuild's kind order, which the summary follows. */
const KIND_ORDER = ['source', 'loader', 'seed', 'view', 'table', 'incremental', 'asset', 'udf', 'table_fn'];

describe('view summary', () => {
	it('counts nodes by kind in kind order, and those needing a build once each', () => {
		expect(viewSummary(nodes, KIND_ORDER)).toEqual({
			total: 5,
			byKind: [
				{ kind: 'source', count: 1 },
				{ kind: 'view', count: 1 },
				{ kind: 'table', count: 2 },
				{ kind: 'incremental', count: 1 }
			],
			// One status each: an upstream definition change leaves the view current.
			changed: 1,
			behind: 1,
			failed: 1
		});
	});

	it('summarises only the nodes drawn for a selection or the out-of-date filter', () => {
		expect(shownNodes(nodes, { staleOnly: true }).map((n) => n.key)).toEqual(['model:orders', 'model:customers', 'model:order_view']);
		expect(viewSummary(shownNodes(nodes, { selected: new Set(['model:orders']) }), KIND_ORDER).total).toBe(1);
	});
});
