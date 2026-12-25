import { describe, expect, it } from 'vitest';
import { selectionSummary } from './run-labels';

describe('a selection’s title', () => {
	it('titles a selection in one line: a few short selectors as typed, otherwise their count with the full list kept', () => {
		const many = Array.from({ length: 101 }, (_, i) => `asset:a_${i}`);
		expect(selectionSummary(many)).toEqual({ text: '101 nodes', full: many.join(' ') });
		expect(selectionSummary(['asset:a', 'asset:b', 'asset:c'])).toEqual({ text: 'asset:a asset:b asset:c', full: null });
		expect(selectionSummary(['asset:a', 'asset:b', 'asset:c', 'asset:d']).text).toBe('4 nodes');
		const long = ['asset:' + 'x'.repeat(55), 'asset:b'];
		expect(selectionSummary(long, 'selector')).toEqual({ text: '2 selectors', full: long.join(' ') });
		expect(selectionSummary([])).toEqual({ text: 'whole project', full: null });
	});
});
