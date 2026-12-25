import { describe, expect, it } from 'vitest';
import { rankMatches, selectorSuggestions, type Vocabulary } from './selector-suggest';

// A neutral host's selector types: three with values, one without.
const { suggest, nothingMatches, SELECTOR_HINTS, VALUES_OF } = selectorSuggestions<'tags' | 'kinds' | 'checks'>([
	{ type: 'tag', hint: 'nodes with a tag', values: { list: 'tags', group: 'Tags' } },
	{ type: 'kind', hint: 'every node of one kind', values: { list: 'kinds', group: 'Kinds' } },
	{ type: 'asset', hint: 'an asset, by name' },
	{ type: 'check', hint: 'a check, by name', values: { list: 'checks', group: 'Checks' } }
]);
const vocabulary: Vocabulary<'tags' | 'kinds' | 'checks'> = { snapshotId: 's', tags: [{ value: 'finance', count: 3 }], kinds: [], checks: [{ value: 'orders_match_payments', count: 1 }] };
const names = ['raw__orders', 'fact_orders', 'orders_daily', 'orders', 'stg_orders'].map((value) => ({ value, hint: 'asset' }));
const rows = (typed: string) => suggest(typed, vocabulary, names).flatMap((g) => g.items.map((i) => i.insert));

describe('a host’s selector types', () => {
	it('are offered in the order listed, each taking its values from its own list', () => {
		expect(SELECTOR_HINTS.map((h) => h.type)).toEqual(['tag', 'kind', 'asset', 'check']);
		expect(VALUES_OF).toEqual({ tag: 'tags', kind: 'kinds', check: 'checks' });
	});
});

describe('suggestion ranking', () => {
	it('lists an exact match, then names starting with what is typed, then names containing it, each in its own order', () => {
		expect(rankMatches(['xab', 'ab_2', 'ab', 'cab', 'ab_1'], 'AB', 10, (s) => s)).toEqual(['ab', 'ab_2', 'ab_1', 'xab', 'cab']);
		expect(rankMatches(['b', 'a', 'c'], '', 2, (s) => s), 'nothing typed').toEqual(['b', 'a']);
		expect(rankMatches(['xab', 'ab'], 'ab', 1, (s) => s), 'the limit keeps the best').toEqual(['ab']);
	});

	it('puts the node named exactly what is typed first, ahead of other groups’ partial matches', () => {
		expect(rows('orders')[0]).toBe('orders');
		expect(rows('stg_orders')).toEqual(['stg_orders']);
	});

	it('ranks an ambiguous prefix by how it matches, a check starting with it before nodes merely containing it', () => {
		expect(rows('ord')).toEqual(['check:orders_match_payments', 'orders_daily', 'orders', 'raw__orders', 'fact_orders', 'stg_orders']);
	});

	it('still lists a type’s values first when what is typed starts its name', () => {
		expect(rows('tag')[0]).toBe('tag:');
		expect(rows('tag')).toContain('tag:finance');
	});
});

describe('suggestions after operators, and saying nothing matches', () => {
	it('offers the far end of a path between as node names, and what follows a comma as a new part', () => {
		expect(rows('stg_orders~fact')).toEqual(['stg_orders~fact_orders']);
		expect(rows('stg_orders~fact+')).toEqual(['stg_orders~fact_orders+']);
		expect(rows('tag:finance,stg_o')).toEqual(['tag:finance,stg_orders']);
		expect(rows('stg_orders~')).toEqual([]);
		expect(rows('tag:finance,~stg'), 'a path between needs a start').toEqual([]);
		const runs = [{ insert: 'failed:run-1+', type: 'failed', label: 'run-1', complete: true }];
		expect(suggest('stg_orders,fai', vocabulary, names, [], runs)[0].items.map((i) => i.insert), 'run selectors after a pasted comma').toEqual(['stg_orders,failed:run-1+']);
	});

	it('keeps a trailing + on what it offers for the name before it', () => {
		expect(rows('stg_orders+')).toEqual(['stg_orders+']);
		expect(rows('+fact_orders+')).toEqual(['+fact_orders+']);
	});

	it('says nothing matches a word the suggestions cover, never a glob, a run selector, a type without values or an unfinished operator', () => {
		const none = (typed: string, v: typeof vocabulary | null = vocabulary, n = names) => nothingMatches(typed, suggest(typed, v, n), v, n);
		expect(['zzz', 'tag:zzz', 'check:zzz', 'stg_orders~zzz', '+zzz+'].map((t) => none(t))).toEqual([true, true, true, true, true]);
		expect(['', 'stg_orders', 'stg_*', 'failed:run-1+', 'asset:zzz', 'kind:zzz', 'stg_orders~', 'a,'].map((t) => none(t))).toEqual([false, false, false, false, false, false, false, false]);
		// Before the vocabulary or names are known, nothing is said to match nothing.
		expect(none('tag:zzz', null)).toBe(false);
		expect(none('zzz', vocabulary, [])).toBe(false);
	});
});
