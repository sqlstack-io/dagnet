import { withServerStatus, type TestNode } from '../lineage/fixtures/nodes';
import { describe, expect, it } from 'vitest';
import type { CatalogNode, StaleReason } from './types';
import { folderPaths, folderTree, inexactDirs, visibleTreeRows, type TreeRow } from './folder-tree';

/** SQLBuild's layout: models below `sql/models/` and Python below `python/nodes/`, which `path:` selects, and other SQL below `sql/`. */
const LAYOUT = {
	dirOfFolder: (folder: string) =>
		folder === 'python' || folder.startsWith('python/') ? `python/nodes${folder.slice('python'.length)}` : ['seeds', 'sources', 'functions'].includes(folder.split('/')[0]) ? `sql/${folder}` : `sql/models/${folder}`,
	pathSelects: (dir: string) => dir.startsWith('sql/models/') || dir.startsWith('python/nodes/')
};
const treeOf = (nodes: readonly CatalogNode[]) => folderTree(nodes, LAYOUT);

const behind = [{ reason: 'behind', upstream: [], detail: '', since: '2026-11-18T00:00:00Z' }] as StaleReason[];
const node = (key: string, path: string, extra: Partial<CatalogNode> = {}): CatalogNode =>
	withServerStatus({ key, kind: 'table', path, group: null, upstream: [], stale: [], lastOutcome: 'success', lastBuild: { builtAt: '2026-11-18T00:00:00Z' }, ...extra } as CatalogNode);

const nodes = [
	node('card_events', 'sql/models/payments/providers/card/card_events.sql', { stale: behind }),
	node('card_daily', 'sql/models/payments/providers/card/card_daily.sql'),
	node('bank_events', 'sql/models/payments/providers/bank/bank_events.sql'),
	node('settled', 'sql/models/payments/settlement/settled.sql', { lastOutcome: 'failed' }),
	node('payments_summary', 'sql/models/payments/payments_summary.sql'),
	node('orders', 'sql/models/orders/marts/orders.sql'),
	node('raw_orders', 'sql/sources/shop.yml', { kind: 'source' })
];
const label = (r: TreeRow) => (r.kind === 'folder' ? `${'  '.repeat(r.folder.depth)}${r.folder.group}${r.expandable ? (r.expanded ? ' v' : ' >') : ''}` : r.kind === 'node' ? `${'  '.repeat(r.depth)}· ${r.node.key}` : `${'  '.repeat(r.folder.depth + 1)}+${r.hidden} more`);
const rows = (opts: Partial<Parameters<typeof visibleTreeRows>[1]> = {}) =>
	visibleTreeRows(treeOf(nodes), { expanded: new Set(), sort: 'urgency', reverse: false, attentionOnly: false, listNodes: false, ...opts }).map(label);

describe('the catalog folder tree', () => {
	it('selects a folder by path only when that selects exactly what it counts, and only under sql/models/ or python/nodes/', () => {
		const tree = treeOf([
			node('orders', 'sql/models/shop/orders/orders.sql'),
			// A source declared in the folder: a path would select it, though the folder doesn't count it.
			node('raw_returns', 'sql/models/shop/returns/sources.yml', { kind: 'source' }),
			node('returns', 'sql/models/shop/returns/returns.sql'),
			// A node of a declared group whose file sits in the folder.
			node('loyalty', 'sql/models/shop/customers/loyalty.sql', { group: 'crm' }),
			node('customers', 'sql/models/shop/customers/customers.sql'),
			node('codes', 'sql/seeds/lookups/codes.csv', { kind: 'seed' }),
			node('score', 'python/nodes/ml/score.py', { kind: 'asset' })
		]);
		const selection = (path: string) => {
			const find = (fs: ReturnType<typeof folderTree>): ReturnType<typeof folderTree>[number] | undefined => fs.flatMap((f) => (f.path === path ? [f] : [find(f.children)].filter((x) => !!x)))[0];
			return find(tree)?.selection;
		};
		expect(selection('shop/orders')).toBe('path:sql/models/shop/orders');
		expect(selection('shop/returns')).toBe('returns');
		expect(selection('shop/customers')).toBe('customers');
		expect(selection('shop')).toBe('orders returns customers');
		// `path:seeds/…` is rejected: path selectors start at models/ or python/.
		expect([selection('seeds'), selection('seeds/lookups')]).toEqual(['codes', 'codes']);
		expect(selection('python/ml')).toBe('path:python/nodes/ml');
	});

	it('counts each folder with its subfolders, and selects exactly its nodes', () => {
		const [payments, orders] = treeOf(nodes);
		expect([payments.path, payments.total, payments.current, payments.behind, payments.failed]).toEqual(['payments', 5, 3, 1, 1]);
		expect(payments.selection).toBe('path:sql/models/payments');
		expect(payments.children.map((c) => [c.path, c.total, c.selection])).toEqual([
			['payments/providers', 3, 'path:sql/models/payments/providers'],
			['payments/settlement', 1, 'path:sql/models/payments/settlement']
		]);
		expect(payments.members.map((n) => n.key)).toEqual(['payments_summary']);
		expect(orders.total).toBe(1);
		expect(folderPaths(treeOf(nodes))).toEqual(['payments', 'payments/providers', 'payments/providers/card', 'payments/providers/bank', 'payments/settlement', 'orders', 'orders/marts']);
	});

	it('expands in place, most urgent first within each level', () => {
		expect(rows()).toEqual(['payments >', 'orders >']);
		expect(rows({ expanded: new Set(['payments', 'payments/providers']) })).toEqual(['payments v', '  settlement', '  providers v', '    card', '    bank', 'orders >']);
		expect(rows({ expanded: new Set(['payments']), sort: 'group' })).toEqual(['orders >', 'payments v', '  providers >', '  settlement']);
	});

	it('lists a folder’s own nodes after its subfolders when asked, capped with a row for the rest', () => {
		expect(rows({ expanded: new Set(['payments', 'payments/providers/card']), listNodes: true, nodeLimit: 1 })).toEqual(['payments v', '  settlement >', '  providers >', '  · payments_summary', 'orders >']);
		expect(rows({ expanded: new Set(['payments', 'payments/providers', 'payments/providers/card']), listNodes: true, nodeLimit: 1 })).toEqual([
			'payments v',
			'  settlement >',
			'  providers v',
			'    card v',
			'      · card_events',
			'      +1 more',
			'    bank >',
			'  · payments_summary',
			'orders >'
		]);
	});

	it('leaves out fully current folders and nodes when showing only what needs attention', () => {
		expect(rows({ attentionOnly: true, expanded: new Set(['payments', 'payments/providers', 'payments/providers/card']), listNodes: true })).toEqual([
			'payments v',
			'  settlement >',
			'  providers v',
			'    card v',
			'      · card_events'
		]);
	});
});

describe('inexactDirs', () => {
	it('names each listed directory, at any depth above a node, that holds a node not belonging to it', () => {
		const belongs = (n: CatalogNode, dir: string) => n.kind !== 'source' && !(n.key === 'bank_events' && dir === 'sql/models/payments/providers');
		const dirs = new Set(['sql', 'sql/models/payments', 'sql/models/payments/providers', 'sql/models/orders', 'python']);
		expect([...inexactDirs(nodes, dirs, belongs)].sort()).toEqual(['sql', 'sql/models/payments/providers']);
	});
});
