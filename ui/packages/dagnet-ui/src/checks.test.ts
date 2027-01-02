import { createRawSnippet } from 'svelte';
import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import { cellText, parseOutcomeFilter, type CheckRow } from './checks';
import CheckList from './check-list.svelte';

it('keeps the host base on check links and only opens allowed checks in a panel', () => {
	const filtered: CheckRow[] = ['orders', 'inventory'].map((id) => ({ id, name: id, definition: null, latest: null, evaluationMode: 'violations', recentOutcomes: null }));
	const props = {
		checks: { data: filtered, loading: false, error: null, refresh() {} },
		filtered, now: 0, opensCheck: (id: string) => id === 'orders', openRow() {}, to: (path: string) => `/demo${path}`,
		details: createRawSnippet<[CheckRow]>(() => ({ render: () => '<td></td>' }))
	};
	expect(render(CheckList, { props }).body).toContain('href="/demo/checks/orders"');
	const linked = render(CheckList, { props: { ...props, checkHref: (c) => `/quality/${c.id}` } }).body;
	expect(linked).toContain('href="/demo/quality/orders"');
	expect(linked).not.toContain('/quality/inventory');
	const panel = createRawSnippet<[CheckRow]>(() => ({ render: () => '<p>Evidence</p>' }));
	const inline = render(CheckList, { props: { ...props, panel } }).body;
	expect(inline).not.toContain('/checks/');
	expect(inline.match(/aria-expanded="false"/g)).toHaveLength(1);
	const outcomeLabel = (c: CheckRow) => c.id === 'orders' ? { label: 'Warming up', tone: 'orange', changed: true } : null;
	const custom = render(CheckList, { props: { ...props, outcomeLabel } }).body;
	expect(custom).toContain('Warming up');
	expect(custom).toContain('changed');
	expect(custom.match(/Skipped/g)).toHaveLength(1);
});

describe('parseOutcomeFilter', () => {
	it('reads the outcome a link asks for', () => {
		expect(parseOutcomeFilter('failing')).toBe('failing');
		expect(parseOutcomeFilter('warn')).toBe('warn');
	});

	it('shows every check for a missing or unknown outcome', () => {
		expect(parseOutcomeFilter(null)).toBe('all');
		expect(parseOutcomeFilter('broken')).toBe('all');
	});
});

describe('an evidence cell', () => {
	it('renders structured values as JSON and missing keys as NULL', () => {
		expect([cellText({ sku: 7 }), cellText([1, 'a']), cellText(null), cellText(undefined), cellText(false), cellText(3.5)]).toEqual(['{"sku":7}', '[1,"a"]', 'NULL', 'NULL', 'false', '3.5']);
	});
});
