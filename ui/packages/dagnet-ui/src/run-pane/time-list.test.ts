import { describe, expect, it } from 'vitest';
import { TimeMerge } from './time-list';

type Item = { id: string; at: string };
const at = (s: number) => new Date(Date.UTC(2026, 11, 1, 0, 0, s)).toISOString();

/** What the merge promises: a stable sort of the lists one after another, by time. */
const sorted = (lists: readonly (readonly [string, readonly Item[]])[]) => lists.flatMap(([, items]) => items).map((item, order) => ({ item, order })).sort((a, b) => a.item.at.localeCompare(b.item.at) || a.order - b.order).map((x) => x.item.id);

describe('lists merged in time order', () => {
	it('takes in only what each list added and gives what merging them all again would, ties in the lists’ order', () => {
		let seed = 7;
		const rnd = (n: number) => ((seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) >>> 16) % n;
		const keys = ['a', 'b', 'c', 'd'];
		const items = new Map<string, Item[]>(keys.map((k) => [k, []]));
		const merge = new TimeMerge<Item>((i) => i.at);
		let clock = 0;
		for (let step = 0; step < 300; step++) {
			// A list grows by a few items, each at the clock or a little before it, so times tie and interleave.
			const key = keys[rnd(keys.length)];
			const list = items.get(key)!;
			for (let n = rnd(4); n > 0; n--) list.push({ id: `${key}${list.length}`, at: at(Math.max(0, clock - rnd(3))) });
			if (rnd(3) === 0) clock++;
			const lists = keys.map((k) => [k, items.get(k)!] as const);
			expect(merge.merge(lists).map((i) => i.id), `step ${step}`).toEqual(sorted(lists));
		}
		expect([...items.values()].reduce((n, l) => n + l.length, 0), 'the lists grew').toBeGreaterThan(300);
	});

	it('merges afresh when a list is replaced rather than grown, or the lists come in another order', () => {
		const merge = new TimeMerge<Item>((i) => i.at);
		const a = [{ id: 'a0', at: at(1) }, { id: 'a1', at: at(3) }];
		const b = [{ id: 'b0', at: at(2) }];
		expect(merge.merge([['a', a], ['b', b]]).map((i) => i.id)).toEqual(['a0', 'b0', 'a1']);
		const replaced = [{ id: 'x0', at: at(0) }];
		expect(merge.merge([['a', replaced], ['b', b]]).map((i) => i.id)).toEqual(['x0', 'b0']);
		// Same times, other order: the tie goes to the list given first.
		const tie = [{ id: 't0', at: at(2) }];
		expect(merge.merge([['t', tie], ['b', b]]).map((i) => i.id)).toEqual(['t0', 'b0']);
		expect(merge.merge([['b', b], ['t', tie]]).map((i) => i.id)).toEqual(['b0', 't0']);
	});
});
