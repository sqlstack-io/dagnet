import { describe, expect, it } from 'vitest';
import { describeQuery, holdsText, LEVEL_FILTERS, toggleText, type QuickFilter } from './log-query';

const QUICK = {
	...LEVEL_FILTERS,
	checksFailed: { text: 'kind:check outcome:failed', label: 'failed checks' },
	built: { text: 'outcome:built', label: 'built' },
	skipped: { text: 'outcome:skipped', label: 'skipped' }
} satisfies Record<string, QuickFilter>;
const QUICK_LIST: QuickFilter[] = Object.values(QUICK);

describe('the log filter text', () => {
	it('a quick filter adds its words, and a second click takes out only those', () => {
		const on = toggleText('orders ', QUICK.checksFailed.text);
		expect(on).toBe('orders kind:check outcome:failed ');
		expect(holdsText(on, QUICK.checksFailed.text)).toBe(true);
		expect(toggleText(on, QUICK.checksFailed.text)).toBe('orders ');
	});

	it('words typed by hand press the same quick filter, in any order or case', () => {
		expect(holdsText('outcome:FAILED  kind:check', QUICK.checksFailed.text)).toBe(true);
		expect(holdsText('kind:check', QUICK.checksFailed.text)).toBe(false);
	});

	it('a quick filter takes the place of a word with the same key', () => {
		expect(toggleText('level:warn node:a ', QUICK.errors.text)).toBe('node:a level:error ');
		expect(toggleText('outcome:built ', QUICK.skipped.text)).toBe('outcome:skipped ');
	});

	it('the Showing line names a quick filter only when the text is exactly its words', () => {
		expect(describeQuery('outcome:failed kind:check ', QUICK_LIST)).toEqual({ label: 'failed checks', typed: false });
		expect(describeQuery('level:error orders', QUICK_LIST)).toEqual({ label: 'level:error orders', typed: true });
		expect(describeQuery('  ', QUICK_LIST)).toBeNull();
	});
});
