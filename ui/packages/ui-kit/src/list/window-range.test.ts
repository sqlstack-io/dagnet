import { describe, expect, it } from 'vitest';
import { RowHeights, windowRange } from './window-range';

describe('windowRange', () => {
	it('keeps the last short rows reachable after tall rows and a page append', () => {
		const heights = new RowHeights(52);
		for (let i = 0; i < 23; i++) heights.measure(i, 180);
		// 23 wrapped rows and 27 short rows fill the first page.
		expect(heights.offset(50)).toBe(5544);
		expect(windowRange(5544, 520, heights, 0, 100)).toEqual({ first: 50, last: 60 });
		heights.measure(0, 52);
		heights.measure(0, 52);
		expect(heights.offset(100)).toBe(8016);
		expect(windowRange(7495, 521, heights, 0, 100)).toEqual({ first: 89, last: 100 });
	});

	it('draws the rows in view plus the overscan at the top of the list', () => {
		expect(windowRange(0, 520, 52, 8, 1000)).toEqual({ first: 0, last: 18 });
	});

	it('draws overscan rows either side further down', () => {
		expect(windowRange(52 * 100, 520, 52, 8, 1000)).toEqual({ first: 92, last: 118 });
	});

	it('clamps to the end of the list', () => {
		expect(windowRange(52 * 995, 520, 52, 8, 1000)).toEqual({ first: 987, last: 1000 });
	});

	it('keeps first at or before last when the list shrank below the scroll position', () => {
		expect(windowRange(52 * 500, 520, 52, 8, 3)).toEqual({ first: 3, last: 3 });
	});

	it('draws nothing for an empty list', () => {
		expect(windowRange(0, 520, 52, 8, 0)).toEqual({ first: 0, last: 0 });
	});
});
