import { describe, expect, it } from 'vitest';
import { diffPreview, diffStats, groupWarnings, sectionNote, selectedGroup, sharedNote, whitespaceOnly, type PlanRow } from './plan-index';

const head = ['--- previous', '+++ current', '@@ -1,3 +1,3 @@'];

describe('whitespace-only changes', () => {
	it('labels a diff that only moves whitespace', () => {
		expect(whitespaceOnly([...head, '-rows = read("orders",  limit=10)', '-return rows', '+rows = read("orders",', '+    limit=10) return rows'])).toBe(true);
	});

	it("doesn't label a change of case: it's a change", () => {
		expect(whitespaceOnly([...head, '-return read("orders")', '+return Read("Orders")'])).toBe(false);
	});

	it("doesn't label a change of what it reads", () => {
		expect(whitespaceOnly([...head, '-return read("orders")', '+return read("orders_v2")'])).toBe(false);
	});

	it('counts the changed lines, not the diff headers', () => {
		expect(diffStats([...head, ' select', '-  a', '+  b', '+  c'])).toEqual({ added: 2, removed: 1 });
	});
});

describe('notes every row shares', () => {
	const row = (name: string, detail: string, notes: string[] = []): PlanRow => ({ name, action: 'asset', detail, notes, diff: null, diffOf: null, warnings: [], linked: true, fetch: null });

	it('finds the note every row carries, and none when one differs', () => {
		expect(sharedNote([row('a', 'no completed record'), row('b', 'no completed record')])).toBe('no completed record');
		expect(sharedNote([row('a', 'no completed record'), row('b', 'reads orders')])).toBeNull();
		expect(sharedNote([row('a', 'no completed record')])).toBeNull();
	});
});

describe('warnings grouped by message', () => {
	it('groups one message about different names into one row, counting the names it opens with', () => {
		const warnings = [
			...['a', 'b'].flatMap((s) => ['x', 'y', 'z'].map((m) => ({ severity: 'warning', message: `Check '${s}' reads unknown asset '${m}'.` }))),
			{ severity: 'warning', message: 'orders: its declared columns changed but the cache is kept', model_name: 'orders' },
			...[1, 2].map((k) => ({ severity: 'warning', message: `Asset 't${k}' needs provider 'api.r${k}', but no secret was provided. Add a variable named __secret__r${k} (...).` }))
		];
		expect(groupWarnings(warnings).map((g) => [g.template, g.label, g.warnings.length, g.offset])).toEqual([
			['Check … reads unknown asset …', '6 in 2 checks', 6, 0],
			['Asset … needs provider …, but no secret was provided. Add a variable named … (...).', '2 warnings', 2, 6],
			['its declared columns changed but the cache is kept', '1 warning', 1, 8]
		]);
		expect(groupWarnings(warnings.slice(0, 1), 'note').map((g) => g.label), 'counted in the noun it is given').toEqual(['1 note']);
	});
});

describe('warning summaries', () => {
	const clampOf = (asset: string, start: string) => ({ severity: 'warning', message: `explicit start 2026-01-01 is before cursor_start ${start}; the window starts at ${start}`, model_name: asset });
	const shared = [clampOf('daily_orders', '2026-03-01'), clampOf('daily_refunds', '2026-03-01')];
	const differing = [...shared, clampOf('daily_returns', '2026-06-01')];
	const clamp = 'explicit start 2026-01-01 is before cursor_start 2026-03-01; the window starts at 2026-03-01';

	it('spell out the dates a group shares, and elide those that differ, as one word each', () => {
		expect(groupWarnings(shared).map((g) => [g.summary, g.label])).toEqual([[clamp, '2 warnings']]);
		expect(groupWarnings(differing).map((g) => [g.summary, g.label])).toEqual([['explicit start 2026-01-01 is before cursor_start …; the window starts at …', '3 warnings']]);
		expect(groupWarnings(shared.slice(0, 1)).map((g) => g.summary)).toEqual([clamp]);
	});

	it('keep grouping by the template, whatever the values', () => {
		const templates = groupWarnings(differing).map((g) => g.template);
		expect(templates).toEqual(['explicit start …-…-… is before cursor_start …-…-…; the window starts at …-…-…']);
		expect(groupWarnings(shared).map((g) => g.template)).toEqual(templates);
	});

	it('put back a shared name wherever it sits among the elisions', () => {
		const warnings = ['pay', 'ship'].map((step) => ({ severity: 'warning', message: `stg__orders_2 runs check 'checkout' step '${step}' late` }));
		expect(groupWarnings(warnings).map((g) => g.summary)).toEqual(["stg__orders_2 runs check 'checkout' step … late"]);
	});
});

describe('the plan index', () => {
	it('opens on the group the address names, else the first', () => {
		const groups = [{ key: 'changed' }, { key: 'python' }];
		expect(selectedGroup(groups, 'python')?.key).toBe('python');
		expect(selectedGroup(groups, 'nonsense')?.key).toBe('changed');
		expect(selectedGroup(groups, null)?.key).toBe('changed');
		expect(selectedGroup([], 'python')).toBeNull();
	});
});

describe('an opened diff', () => {
	it('shows the first changed lines, then says the rest is cut off', () => {
		const diff = [{ text: '@@', cls: 'hunk' as const }, ...Array.from({ length: 20 }, (_, i) => ({ text: `+${i}`, cls: 'add' as const }))];
		const preview = diffPreview(diff, 12);
		expect(preview.lines).toHaveLength(13);
		expect(preview.cut).toBe(true);
		expect(preview.more).toBe(8);
		expect(diffPreview(diff.slice(0, 5), 12)).toEqual({ lines: diff.slice(0, 5), cut: false, more: 0 });
	});
});

describe('a plan from a server summary', () => {
	it('says the note the counts show every row shares as "all N", and a majority as "N of M"', () => {
		const notes = (count: number) => [{ kind: 'run_reason', value: 'no completed record', count }, { kind: 'kind', value: 'asset', count: 1507 }];
		expect(sectionNote({ section: 'assets', total: 1507, notes: notes(1507) })).toEqual({ row: 'no completed record', all: true, text: 'no completed record (all 1,507)' });
		expect(sectionNote({ section: 'assets', total: 1507, notes: notes(1200) })?.text).toBe('no completed record (1,200 of 1,507)');
		expect(sectionNote({ section: 'assets', total: 1507, notes: notes(700) })).toBeNull();
		expect(sectionNote({ section: 'assets', total: 3, notes: [{ kind: 'reads', value: 'orders', count: 3 }] })?.text).toBe('reads orders (all 3)');
	});
});
