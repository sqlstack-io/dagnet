import { flushSync } from 'svelte';
import { expect, it, vi } from 'vitest';
import type { RunTabCounts } from '../runs';
import type { RunsHost } from './host';
import { createRunsState } from './state.svelte';

it('discards an outstanding page when a filter changes while hidden', async () => {
	const page = Object.assign(new EventTarget(), { hidden: false });
	vi.stubGlobal('document', page);
	let url = $state.raw(new URL('https://example.com/runs?q=old'));
	let finish!: () => void;
	const pending = new Promise<void>((resolve) => (finish = resolve));
	const read = vi.fn(async () => {
		await pending;
		return { rows: [{ run: { id: 'old' } }], unreadable: [], nextCursor: null, counts: { active: 1, queued: 0 } };
	});
	let list!: ReturnType<typeof createRunsState>;
	const teardown = $effect.root(() => {
		list = createRunsState({ get url() { return url; }, scope: { locationId: 'inventory' },
			onChange: () => () => {}, client: { listRunRows: read } } as unknown as RunsHost);
	});
	try {
		flushSync();
		page.hidden = true;
		url = new URL('https://example.com/runs?q=new');
		flushSync();
		finish();
		await read.mock.results[0].value;
		page.hidden = false;
		page.dispatchEvent(new Event('visibilitychange'));
		expect(read).toHaveBeenCalledTimes(2);
		expect(list.rows).toEqual([]);
		expect(list.counts).toBeNull();
	} finally {
		teardown();
		vi.unstubAllGlobals();
	}
});

it('keeps separate tab counts for the current filter while a sparse page loads more', async () => {
	vi.stubGlobal('document', new EventTarget());
	let url = $state.raw(new URL('https://example.com/runs'));
	let finish!: (counts: RunTabCounts) => void;
	const delayed = new Promise<RunTabCounts>((resolve) => (finish = resolve));
	const host = {
		get url() { return url; },
		scope: { locationId: 'orders' },
		onChange: () => () => {},
		client: {
			listRunRows: async () => ({ rows: [], unreadable: [], nextCursor: 'older' }),
			runTabCounts: () => url.search ? delayed : Promise.resolve({ active: 9, queued: 7 })
		}
	} as unknown as RunsHost;
	let list!: ReturnType<typeof createRunsState>;
	const teardown = $effect.root(() => { list = createRunsState(host); });
	try {
		flushSync();
		await vi.waitFor(() => expect(list.counts).toEqual({ active: 9, queued: 7 }));
		url = new URL('https://example.com/runs?q=orders');
		flushSync();
		await vi.waitFor(() => expect(list.loading).toBe(false));
		expect(list.counts).toBeNull();
		await list.loadMore();
		finish({ active: 1, queued: 0 });
		await vi.waitFor(() => expect(list.counts).toEqual({ active: 1, queued: 0 }));
	} finally {
		teardown();
		vi.unstubAllGlobals();
	}
});
