// Window bounds for fixed rows and rows whose heights are measured as they appear.

import { SvelteMap } from 'svelte/reactivity';

export interface WindowRange {
	/** Index of the first row to draw. */
	first: number;
	/** One past the index of the last row to draw. */
	last: number;
}

/** A sparse Fenwick tree stores only deviations from the estimate. Measuring one row or
 * finding a spacer height never scans the list, even as another page is appended. */
export class RowHeights {
	private readonly extra = new SvelteMap<number, number>();
	constructor(private readonly estimate: number) {}

	offset(end: number): number {
		let total = end * this.estimate;
		for (let i = end; i > 0; i -= i & -i) total += this.extra.get(i) ?? 0;
		return total;
	}

	measure(index: number, height: number) {
		if (index < 0 || height <= 0) return;
		const delta = height - (this.offset(index + 1) - this.offset(index));
		if (!delta) return;
		for (let i = index + 1; i < 2 ** 31; i += i & -i) {
			const value = (this.extra.get(i) ?? 0) + delta;
			if (value) this.extra.set(i, value);
			else this.extra.delete(i);
		}
	}

	/** First boundary at or beyond a pixel position. */
	boundary(pixel: number, count: number): number {
		let low = 0, high = count;
		while (low < high) {
			const mid = Math.floor((low + high) / 2);
			if (this.offset(mid) < pixel) low = mid + 1;
			else high = mid;
		}
		return low;
	}
}

/**
 * The rows to draw for a scroll position: those in view plus `overscan` rows either side,
 * clamped to the list. `first` never passes `last`, even when the list shrank below the old
 * scroll position.
 */
export function windowRange(scrollTop: number, viewHeight: number, rowHeight: number | RowHeights, overscan: number, count: number): WindowRange {
	if (typeof rowHeight !== 'number') {
		const start = rowHeight.boundary(scrollTop, count);
		return {
			first: Math.max(0, start - (rowHeight.offset(start) > scrollTop ? 1 : 0) - overscan),
			last: Math.min(count, rowHeight.boundary(scrollTop + viewHeight, count) + overscan)
		};
	}
	const last = Math.max(0, Math.min(count, Math.ceil((scrollTop + viewHeight) / rowHeight) + overscan));
	const first = Math.min(last, Math.max(0, Math.floor(scrollTop / rowHeight) - overscan));
	return { first, last };
}
