import { createRawSnippet, type ComponentProps } from 'svelte';
import { render } from 'svelte/server';
import { expect, it } from 'vitest';
import PlanView from './plan-view.svelte';

const empty = createRawSnippet(() => ({ render: () => '<span></span>' }));
type Props = ComponentProps<typeof PlanView>;

it.each([
	{ words: {}, noun: 'node', title: 'Planning on the location…' },
	{ words: { nodeNoun: 'model', planningTitle: 'Planning models…' }, noun: 'model', title: 'Planning models…' }
])('renders the Plan host vocabulary for $noun', ({ words, noun, title }) => {
	const page = (count: number, waiting: 'plan' | 'check' | null = null) => render(PlanView, {
		props: {
			host: { demo: true, ...words } as Props['host'],
			core: {
				cmd: 'test', withinRuns: [], stillRunning: [], blockedNodes: [], shownError: () => null,
				shown: { verb: 'test', writeSet: [] }, picked: Array(count), optionChips: { shown: [], more: [] },
				waiting, listShowing: !waiting,
				assisted: { typed: '', notes: [], items: [{ key: 'orders', label: 'orders', group: 'Nodes', count, tags: [], facts: [], detail: [] }] }
			} as unknown as Props['core'],
			tab: 'plan', tabs: [], wide: false, tabReady: false, onview: () => {},
			notice: empty, empty, ownPlan: empty, timings: empty, tabBody: empty, browser: empty, nodes: empty, run: empty
		}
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
});
