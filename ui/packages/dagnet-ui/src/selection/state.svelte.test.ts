import { flushSync } from 'svelte';
import { expect, it, vi } from 'vitest';
import { useSelectionHost, type SelectionHost } from './host';
import { createSelection, EVALUATE_DELAY_MS, type SelectionState } from './state.svelte';

it('recovers missing suggestions even when the server refuses an incomplete selector', async () => {
	const vocabulary = { snapshotId: 'orders', tags: [{ value: 'daily', count: 2 }] };
	useSelectionHost({
		scope: { locationId: 'orders' },
		supports: () => true,
		selectionVocabulary: vi.fn().mockRejectedValueOnce(new Error('offline')).mockResolvedValue(vocabulary),
		evaluateSelection: async () => ({ snapshotId: 'orders', error: { message: 'Choose a tag' } })
	} as unknown as SelectionHost);
	vi.useFakeTimers();
	let selection!: SelectionState;
	const dispose = $effect.root(() => {
		selection = createSelection();
	});
	try {
		flushSync();
		await vi.advanceTimersByTimeAsync(1000);
		expect(selection.vocabulary).toBeNull();
		selection.select = 'tag:';
		flushSync();
		await vi.advanceTimersByTimeAsync(EVALUATE_DELAY_MS);
		expect(selection.problem?.message).toBe('Choose a tag');
		expect(selection.vocabulary).toEqual(vocabulary);
	} finally {
		dispose();
		vi.useRealTimers();
	}
});
