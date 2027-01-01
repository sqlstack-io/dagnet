import { flushSync } from 'svelte';
import { expect, it, vi } from 'vitest';
import type { RunRow, RunTabCounts } from '../runs';
import type { RunsHost } from './host';
import { createRunsState } from './state.svelte';

it('preserves the loaded window after a refresh returns two pages at once', async () => {
	vi.stubGlobal('document', new EventTarget());
	let signal!: Parameters<RunsHost['onChange']>[0];
	const all = Array.from({ length: 100 }, (_, id) => ({ run: { id: String(id) } } as RunRow));
	const read = vi.fn(async (_scope: unknown, query: { cursor: string | null; limit: number }) => ({
		rows: query.cursor ? all.slice(50) : all.slice(0, query.limit), unreadable: [], nextCursor: query.limit === 50 && !query.cursor ? 'second' : 'third', counts: { active: 0, queued: 0 }
	}));
	let list!: ReturnType<typeof createRunsState>;
	const teardown = $effect.root(() => {
		list = createRunsState({ url: new URL('https://example.com/runs'), scope: { locationId: 'orders' },
			onChange: (handler: typeof signal) => { signal = handler; return () => {}; }, client: { listRunRows: read } } as unknown as RunsHost);
	});
	try {
		flushSync();
		await vi.waitFor(() => expect(list.rows).toHaveLength(50));
		await list.loadMore();
		for (let i = 0; i < 2; i++) {
			signal('run:0', { order: all.slice(0, 50).map(row => row.run.id), rows: [all[0]], counts: { active: 0, queued: 0 }, nextCursor: 'second', unreadable: [] });
			await vi.waitFor(() => expect(list.loading).toBe(false));
			expect(list.rows).toHaveLength(100);
		}
	} finally {
		teardown();
		vi.unstubAllGlobals();
	}
});

it.each([false, true])('keeps the newer result across a gap read (mixed updates: %s)', async (mixed) => {
	vi.stubGlobal('document', new EventTarget());
	let signal!: Parameters<RunsHost['onChange']>[0];
	let reads = 0;
	const read = async () => {
		const recovered = ++reads > 2;
		const rows = [{ run: { id: 'a', status: mixed ? 'running' : 'success' }, eventId: 12 }];
		if (mixed) rows.push({ run: { id: 'b', status: recovered ? 'success' : 'running' }, eventId: recovered ? 13 : 10 });
		return { rows, unreadable: [], nextCursor: null, counts: { active: rows.filter(r => r.run.status === 'running').length, queued: 0 } };
	};
	let list!: ReturnType<typeof createRunsState>;
	const teardown = $effect.root(() => {
		list = createRunsState({ url: new URL('https://example.com/runs'), scope: { locationId: 'orders' },
			onChange: (handler: typeof signal) => { signal = handler; return () => {}; }, client: { listRunRows: read } } as unknown as RunsHost);
	});
	try {
		flushSync();
		signal('all');
		const order = mixed ? ['a', 'b'] : ['a'];
		signal('run:a', { order, rows: [{ run: { id: 'a', status: 'running' }, eventId: 11 } as RunRow], counts: { active: order.length, queued: 0 }, nextCursor: null, unreadable: [] });
		if (mixed) signal('run:b', { order, rows: [{ run: { id: 'b', status: 'success' }, eventId: 13 } as RunRow], counts: { active: 1, queued: 0 }, nextCursor: null, unreadable: [] });
		await vi.waitFor(() => expect(list.loading).toBe(false));
		expect(list.rows.map(row => row.eventId)).toEqual(mixed ? [12, 13] : [12]);
		expect(list.rows.at(-1)?.run.status).toBe('success');
		expect(list.counts?.active).toBe(mixed ? 1 : 0);
	} finally {
		teardown();
		vi.unstubAllGlobals();
	}
});

it('keeps changes received during a gap read without issuing a second read', async () => {
	vi.stubGlobal('document', new EventTarget());
	let signal!: Parameters<RunsHost['onChange']>[0];
	let finish!: () => void;
	const pending = new Promise<void>((resolve) => (finish = resolve));
	const read = vi.fn(async () => {
		await pending;
		return { rows: [], unreadable: [], nextCursor: null, counts: { active: 0, queued: 0 } };
	});
	let list!: ReturnType<typeof createRunsState>;
	const teardown = $effect.root(() => {
		list = createRunsState({ url: new URL('https://example.com/runs'), scope: { locationId: 'orders' },
			onChange: (handler: typeof signal) => { signal = handler; return () => {}; }, client: { listRunRows: read } } as unknown as RunsHost);
	});
	try {
		flushSync();
		signal('all');
		for (const id of ['a', 'b']) {
			const order = id === 'a' ? ['a'] : ['b', 'a'];
			signal(`run:${id}`, { order, rows: [{ run: { id } } as import('../runs').RunRow], unreadable: [], nextCursor: null, counts: { active: order.length, queued: 0 } });
		}
		finish();
		await vi.waitFor(() => expect(list.rows.map(row => row.run.id)).toEqual(['b', 'a']));
		expect(list.counts?.active).toBe(2);
		expect(read).toHaveBeenCalledTimes(2);
	} finally {
		teardown();
		vi.unstubAllGlobals();
	}
});

it('does not restore a completed run to Active during recovery', async () => {
	vi.stubGlobal('document', new EventTarget());
	let signal!: Parameters<RunsHost['onChange']>[0];
	const active = { rows: [{ run: { id: 'a', status: 'running' }, eventId: 11 } as RunRow], unreadable: [], nextCursor: null, counts: { active: 1, queued: 0 } };
	const read = vi.fn().mockResolvedValueOnce(active).mockResolvedValue({ ...active, rows: [], counts: { active: 0, queued: 0 } });
	let list!: ReturnType<typeof createRunsState>;
	const teardown = $effect.root(() => {
		list = createRunsState({ url: new URL('https://example.com/runs?tab=active'), scope: { locationId: 'orders' }, queryAware: true,
			onChange: (handler: typeof signal) => { signal = handler; return () => {}; }, client: { listRunRows: read } } as unknown as RunsHost);
	});
	try {
		flushSync();
		await vi.waitFor(() => expect(list.rows).toHaveLength(1));
		signal('all');
		signal('run:a', { ...active, order: ['a'], members: {} });
		await vi.waitFor(() => expect(list.loading).toBe(false));
		expect(list.rows).toEqual([]);
		expect(list.counts?.active).toBe(0);
	} finally {
		teardown();
		vi.unstubAllGlobals();
	}
});

it.each([true, false])('buffers group changes across expansion (children first: %s)', async (childrenFirst) => {
	vi.stubGlobal('document', new EventTarget());
	let signal!: Parameters<RunsHost['onChange']>[0];
	const parent = Promise.withResolvers<void>();
	const child = Promise.withResolvers<void>();
	const row = (id: string, status: string) => ({ run: { id, status, queuedAt: '2026-01-01' } } as RunRow);
	const page = { unreadable: [], nextCursor: null, counts: { active: 1, queued: 0 } };
	const read = vi.fn(async (_: unknown, query: { parentRunId?: string }) => {
		if (query.parentRunId) await child.promise;
		else await parent.promise;
		return { ...page, rows: [row(query.parentRunId ? 'child' : 'group', 'queued')] };
	});
	let list!: ReturnType<typeof createRunsState>;
	const teardown = $effect.root(() => {
		list = createRunsState({ url: new URL('https://example.com/runs'), scope: { locationId: 'orders' }, queryAware: true,
			onChange: (handler: typeof signal) => { signal = handler; return () => {}; }, client: { listRunRows: read } } as unknown as RunsHost);
	});
	try {
		flushSync();
		list.toggleExpanded('group');
		flushSync();
		signal('all');
		(childrenFirst ? child : parent).resolve();
		const first = read.mock.calls.findLastIndex(([, query]) => Boolean(query.parentRunId) === childrenFirst);
		await read.mock.results[first].value;
		signal('run:child', { ...page, order: ['group'], rows: [row('child', 'success')], members: { group: ['child'] } });
		signal('run:group', { ...page, order: ['group'], rows: [row('group', 'success')], members: {} });
		(childrenFirst ? parent : child).resolve();
		await vi.waitFor(() => expect(list.display.map(d => d.row.run.status)).toEqual(['success', 'success']));
		expect(read).toHaveBeenCalledTimes(3);

		// The feed includes the parent even when only the child changes.
		const group = { ...row('group', 'running'), eventId: 26 };
		const queued = { ...row('child', 'queued'), eventId: 27 };
		const running = { ...row('child', 'running'), eventId: 28 };
		const update = { ...page, order: ['group'], members: { group: ['child'] } };
		read.mockClear();
		read.mockImplementation(async (_, query) => ({ ...page,
			rows: [query.parentRunId ? running : group] }));
		list.refresh();
		signal('run:child', { ...update, rows: [group, queued] });
		await vi.waitFor(() => expect(list.loading).toBe(false));
		expect(list.display.map(d => d.row.eventId)).toEqual([26, 28]);
		expect(read).toHaveBeenCalledTimes(2);

		// Same parent, but this time the feed has the newer child.
		read.mockImplementation(async (_, query) => ({ ...page, rows: [query.parentRunId ? queued : group] }));
		list.refresh();
		signal('run:child', { ...update, rows: [group, running] });
		await vi.waitFor(() => expect(list.loading).toBe(false));
		expect(list.display.map(d => d.row.run.status)).toEqual(['running', 'running']);
		expect(list.display.map(d => d.row.eventId)).toEqual([26, 28]);

		// The snapshot is ahead for one sibling and behind for the other. Reconcile both.
		const sibling = (status: string, eventId: number) => ({ ...row('sibling', status), eventId });
		read.mockClear();
		let recovered = false;
		read.mockImplementation(async (_, query) => {
			if (!query.parentRunId) return { ...page, rows: [group] };
			const other = recovered ? sibling('running', 30) : sibling('queued', 29);
			recovered = true;
			return { ...page, rows: [running, other] };
		});
		list.refresh();
		signal('run:sibling', { ...update, members: { group: ['child', 'sibling'] }, rows: [group, queued, sibling('running', 30)] });
		await vi.waitFor(() => expect(list.loading).toBe(false));
		expect(read).toHaveBeenCalledTimes(4);
		expect(list.display.map(d => d.row.eventId)).toEqual([26, 28, 30]);

		// A later snapshot can include a new run absent from the buffered order.
		read.mockImplementation(async (_, query) => ({ ...page, counts: { active: 2, queued: 1 },
			rows: query.parentRunId ? [row('child', 'success')] : [row('new', 'queued'), row('group', 'success')] }));
		list.refresh();
		signal('run:child', { ...page, order: ['group'], rows: [row('child', 'success')], members: { group: ['child'] } });
		await vi.waitFor(() => expect(list.loading).toBe(false));
		expect(list.rows.map(r => r.run.id)).toEqual(['new', 'group']);
		expect(list.counts?.active).toBe(2);
	} finally {
		teardown();
		vi.unstubAllGlobals();
	}
});

it('keeps the latest group recovery when the earlier read returns first', async () => {
	vi.stubGlobal('document', new EventTarget());
	const pending: ((status: string) => void)[] = [];
	const read = async (_: unknown, query: { parentRunId?: string }) => {
		const status = query.parentRunId ? await new Promise<string>(resolve => pending.push(resolve)) : 'success';
		return { rows: [{ run: { id: query.parentRunId ? 'child' : 'group', status } }], unreadable: [], nextCursor: null, counts: { active: 0, queued: 0 } };
	};
	let list!: ReturnType<typeof createRunsState>;
	const teardown = $effect.root(() => {
		list = createRunsState({ url: new URL('https://example.com/runs'), scope: { locationId: 'orders' }, queryAware: true,
			onChange: () => () => {}, client: { listRunRows: read } } as unknown as RunsHost);
	});
	try {
		flushSync();
		list.toggleExpanded('group');
		list.refresh();
		list.refresh();
		pending[0]('running');
		pending[1]('success');
		await vi.waitFor(() => expect(list.display[1]?.row.run.status).toBe('success'));
	} finally {
		teardown();
		vi.unstubAllGlobals();
	}
});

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
