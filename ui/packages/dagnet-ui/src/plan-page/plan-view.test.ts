import { createRawSnippet, type ComponentProps } from 'svelte';
import { render } from 'svelte/server';
import { expect, it } from 'vitest';
import PlanHost from './fixtures/plan-host.svelte';

const empty = createRawSnippet(() => ({ render: () => '<span></span>' }));
type Props = ComponentProps<typeof PlanHost>['page'];

it.each([
	{ words: {}, noun: 'node', title: 'Planning on the location…' },
	{ words: { nodeNoun: 'model', planningTitle: 'Planning models…' }, noun: 'model', title: 'Planning models…' }
])('renders the Plan host vocabulary for $noun', ({ words, noun, title }) => {
	const page = (count: number, waiting: 'plan' | 'check' | null = null, build?: 'normal' | 'one' | 'all') => render(PlanHost, {
		props: { blocked: build === 'normal' ? undefined : build, page: {
			host: { demo: true, ...words } as Props['host'],
			core: {
				cmd: 'test', withinRuns: [], stillRunning: [], blockedNodes: [], shownError: () => null,
				shown: { verb: build ? 'build' : 'test', writeSet: [] }, plan: build ? {} : null, picked: Array(count), optionChips: { shown: [], more: [] },
				waiting, listShowing: !waiting && !build,
				assisted: { typed: '', notes: [], items: [{ key: 'orders', label: 'orders', group: 'Nodes', count, tags: [], facts: [], detail: [] }] }
			} as unknown as Props['core'],
			tab: 'plan', tabs: [], wide: false, tabReady: false, onview: () => {},
			notice: empty, empty, ownPlan: empty, timings: empty, tabBody: empty, nodes: empty, run: empty
		} }
	}).body;
	const heading = noun === 'node' ? 'Nodes' : 'Models';
	const two = page(2);
	expect(two).toContain(`title="${heading} it selects"`);
	const text = (html: string) => html.replace(/<[^>]*>/g, '');
	expect(text(two)).toContain(heading);
	expect(text(page(1))).toMatch(new RegExp(`1 ${noun}\\b`));
	expect(text(two)).toContain(`2 ${noun}s`);
	expect(page(2, 'plan')).toContain(title);
	expect(page(2, 'check')).toContain('Checking the command…');
	expect(page(0, null, 'normal')).toContain('Nothing to run for this selection.');
	expect(text(page(0, null, 'one'))).toContain(`Can’t run 1 ${noun}`);
	const build = page(2, null, 'normal');
	expect(build).not.toContain('Nothing to run');
	expect(text(build)).toContain(`Build 2 ${noun}s`);
	expect(text(build.replace(/<wbr\s*\/?>/g, '|'))).toContain('reports/|fulfillment.|orders_|by_|shipping_|region_|and_|delivery_|month_|for_|north');
	const blocked = page(2, null, 'one');
	expect(text(blocked)).toContain(`Can’t run 1 ${noun}`);
	const headers = Array.from(blocked.matchAll(/<th\b[^>]*>(.*?)<\/th>/gs), (match) => text(match[1]).trim());
	expect(headers).toContain(heading.slice(0, -1));
	expect(text(page(2, null, 'all'))).toContain(`Can’t run every ${noun}`);
});
