import { createRawSnippet } from 'svelte';
import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import { withServerStatus } from '../lineage/fixtures/nodes';
import { selectionHost, useSelectionHost } from '../selection/host';
import { selectorSuggestions } from '../selector-suggest';
import CatalogList from './catalog-list.svelte';
import type { CatalogListHost } from './list-host';
import type { CatalogNode } from './types';

useSelectionHost({
	url: new URL('https://app.test/catalog'),
	goto: async () => {},
	scope: null,
	readOnly: false,
	recentKey: 'catalog-list-test',
	supports: () => false,
	evaluateSelection: () => Promise.reject(new Error('not served')),
	selectionVocabulary: () => Promise.reject(new Error('not served')),
	suggestions: selectorSuggestions([]),
	icons: {},
	cli: 'dgn',
	canLaunch: false,
	launchRefusal: () => null,
	plan: () => {},
	to: (path) => path
});

const icon = (() => {}) as unknown as CatalogListHost<CatalogNode>['vocabulary']['icons']['default'];
const node = (i: number): CatalogNode =>
	withServerStatus({ key: `asset:n${i}`, kind: 'asset', path: `python/nodes/n${i}.py`, group: null, upstream: [], stale: [], lastOutcome: 'success', lastBuild: { builtAt: '2026-11-18T00:00:00Z' } } as unknown as CatalogNode);

/** A host whose `filter`, which keeps the nodes `keep` keeps, counts how often the list reads it. */
function countingHost(nodes: CatalogNode[], keep: (node: CatalogNode) => boolean = () => true) {
	let reads = 0;
	const control = createRawSnippet(() => ({ render: () => '<span></span>' }));
	const host: CatalogListHost<CatalogNode> = {
		url: new URL('https://app.test/catalog'),
		replaceUrl: async () => {},
		to: (path) => path,
		openRow: () => {},
		now: Date.parse('2026-11-19T00:00:00Z'),
		catalog: { data: nodes, error: null, loading: false, refresh: () => {} },
		vocabulary: { icons: { default: icon }, kindOrder: ['asset'], kindPlural: () => 'Assets', pathSelects: () => false, dirOfFolder: (folder) => folder, selectorOf: (key) => key },
		readOnly: false,
		kindTabs: { ids: ['asset'], of: () => 'asset', label: () => 'Assets', parse: () => null },
		nodeHref: (key) => `/catalog/${key}`,
		get filter() {
			reads++;
			return { keep, control };
		}
	};
	return { host, reads: () => reads };
}

// The page's top bar counts what the list shows, as a product's does.
const topbar = createRawSnippet((args: () => { shown: readonly CatalogNode[] }) => ({ render: () => `<div>${args().shown.length}</div>` }));

describe('the catalog list', () => {
	it('uses the empty time label only for missing timestamps', () => {
		const { host } = countingHost([{ ...node(0), statusAt: null }, node(1), { ...node(2), kind: 'source', statusAt: null }]);
		const before = render(CatalogList, { props: { host, topbar } }).body;
		expect(before.match(/Never/g)).toHaveLength(1);
		host.emptyTimeLabel = 'No rows';
		expect(render(CatalogList, { props: { host, topbar } }).body).toBe(before.replace('Never', 'No rows'));
	});

	it('uses product statuses for links and counts even without a build status', () => {
		const original = selectionHost();
		const { host } = countingHost([0, 1, 2].map((i) => ({ ...node(i), status: null, stale: null })));
		host.url.search = '?status=lagging&view=folders';
		host.builtLabel = 'Last refreshed';
		host.vocabulary.statuses = {
			choices: [
				{ value: 'fresh', label: 'Fresh', tone: 'var(--sb-success)' },
				{ value: 'lagging', label: 'Lagging', tone: 'var(--sb-warning)' }
			],
			of: (key) => key === 'asset:n1' ? 'lagging' : 'fresh'
		};
		try {
			useSelectionHost({ ...original, nodeNoun: 'model', copyCommand: { label: 'sqt build --select …', format: ({ select }) => `sqt build --select ${select}` } });
			const { body } = render(CatalogList, { props: { host, topbar } });
			expect(body).toContain('1 of 3 models');
			expect(body).toContain('Last refreshed');
			expect(body).toContain('sqt build --select …');
			expect(body).toContain('Lagging');
			expect(body).not.toContain('By folder');
		} finally {
			useSelectionHost(original);
		}
	});

	it("reads the host's filter once for the list, not once for each node", () => {
		const readsFor = (count: number) => {
			const { host, reads } = countingHost(Array.from({ length: count }, (_, i) => node(i)));
			// The result renders when its body is read.
			expect(render(CatalogList, { props: { host, topbar } }).body).toContain(`<div>${count}</div>`);
			return reads();
		};
		const few = readsFor(10);
		expect(readsFor(1_000)).toBe(few);
	});

	it("shows only the nodes the host's filter keeps", () => {
		const { host } = countingHost(Array.from({ length: 10 }, (_, i) => node(i)), (n) => Number(n.key.slice('asset:n'.length)) % 3 === 0);
		expect(render(CatalogList, { props: { host, topbar } }).body).toContain('<div>4</div>');
	});
});
