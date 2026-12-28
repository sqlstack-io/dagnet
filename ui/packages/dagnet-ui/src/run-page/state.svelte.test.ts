import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Resource } from '@sqlstack/ui-kit/list/resource';
import { ApiError, isRefusal } from '../api-errors';
import { launches, noteLaunched, trackLaunch } from '../launches.svelte';
import type { Run, RunNode } from '../runs';
import type { RunPageClient, RunPageDetail, RunPageHost } from './host';
import { runState, type FollowedRun } from './state.svelte';

// The run page's reads as both apps' resources show them: a rejection sets the error at once and a refusal drops the
// earlier answer, as SQLBuild's and DagNet's createResource do; an answer clears the error. Every error shown is kept.

type Detail = RunPageDetail<Run, RunNode>;
const RUN = 'run-1';

function aRun(id: string, jobKey: string, status = 'running'): Run {
	return { id, status, kind: 'job', jobKey, parentRunId: null, startedAt: '2026-12-26T06:00:00Z', snapshotGeneration: 1, children: [] } as unknown as Run;
}

function detailOf(children: Run[] = []): Detail {
	return { run: { ...aRun(RUN, 'nightly'), kind: children.length ? 'job_group' : 'job' } as Run, children, nodes: [] } as unknown as Detail;
}

type Follow = (id: string) => Promise<FollowedRun>;

function page(follow: Follow, detail: Detail | (() => Detail | null) = detailOf()) {
	const listeners = new Set<(signal: { channel: string }) => void>();
	const client = {
		getRunDetail: async () => (typeof detail === 'function' ? detail() : detail),
		getRunEdges: async () => [],
		getRunFamily: async () => null,
		listPublications: async () => [],
		listQueue: async () => [],
		getRunNodeErrors: async () => [],
		supports: () => true,
		changes: {
			subscribe: (listener: (signal: { channel: string }) => void) => {
				listeners.add(listener);
				return () => listeners.delete(listener);
			}
		}
	} as unknown as RunPageClient<Detail>;
	const host = {
		app: { scope: { locationId: 'orders' }, now: Date.now(), snapshot: null, can: () => true, client },
		resource<T>(load: (c: RunPageClient<Detail>, scope: { locationId: string }) => Promise<T>): Resource<T> {
			let data = $state.raw<T | undefined>(undefined);
			let error = $state<string | null>(null);
			let loading = $state(true);
			/** Each error this read showed, null for an answer. */
			const shown: (string | null)[] = [];
			let asked = 0;
			const refresh = () => {
				const ask = ++asked;
				loading = true;
				load(client, { locationId: 'orders' }).then(
					(value) => {
						// An answer to a read a newer one replaced is ignored, as both apps' resources do.
						if (ask !== asked) return;
						data = value;
						error = null;
						loading = false;
						shown.push(null);
					},
					(reason: unknown) => {
						if (ask !== asked) return;
						if (isRefusal(reason)) data = undefined;
						error = reason instanceof Error ? reason.message : String(reason);
						loading = false;
						shown.push(error);
					}
				);
			};
			const resource = {
				get data() {
					return data;
				},
				get error() {
					return error;
				},
				get loading() {
					return loading;
				},
				refresh,
				shown
			};
			// Read again when anything `load` reads as it starts changes, such as the runs a group read covers.
			$effect(() => refresh());
			return resource;
		},
		selection: () => ({ select: '', exclude: '', keys: null }),
		open: vi.fn(async () => {}),
		workOf: () => 'build',
		errorMessage: (e: unknown) => String(e),
		noErrorText: '',
		asked: ''
	} as unknown as RunPageHost<Run, RunNode, Detail, string, { select: string; exclude: string; keys: null }>;
	let view!: ReturnType<typeof runState>;
	const stop = $effect.root(() => {
		view = runState(host, RUN, (id) => follow(id)) as ReturnType<typeof runState>;
	});
	/** Each error the log's read showed, null for an answer. */
	const shown = (view.followRes as unknown as { shown: (string | null)[] }).shown;
	/** A change on `channel`, as the server's change feed sends it. */
	const signal = (channel: string) => listeners.forEach((listener) => listener({ channel }));
	return { view, shown, stop, signal, open: host.open };
}

const lines = (id: string): FollowedRun => ({ id, events: [], lines: [{ runId: id, invocationId: id, stream: 'stdout', at: '2026-12-26T06:00:01Z', text: `${id} line`, error: false, nodeKey: null }], logs: [] });

/** Lets every timer due within `ms` fire, with the promises they start. */
async function pass(ms: number) {
	await vi.advanceTimersByTimeAsync(ms);
	flushSync();
}

describe('the run page riding out failed follow reads', () => {
	beforeEach(() => {
		vi.useFakeTimers();
		vi.stubGlobal('requestAnimationFrame', (f: () => void) => setTimeout(f, 0));
	});
	afterEach(() => {
		vi.useRealTimers();
		vi.unstubAllGlobals();
	});

	it('shows no error when one failed read is followed by a success', async () => {
		let failNext = false;
		const { view, shown, stop, signal } = page(async (id) => {
			if (failNext) {
				failNext = false;
				throw new ApiError('control-store operation failed', 500);
			}
			return lines(id);
		});
		await pass(300);
		// The page has loaded; the next read, which a change on the run asks for, fails once.
		failNext = true;
		signal(`run:${RUN}`);
		view.followRes.refresh();
		await pass(300);
		await pass(1000);
		expect({ errors: shown.filter((e) => e !== null), error: view.followRes.error, lines: view.output.length }).toEqual({ errors: [], error: null, lines: 1 });
		stop();
	});

	it('shows repeated failures once they last, retries without a change signal, and clears the error on the next success', async () => {
		let failing = true;
		const { view, stop } = page(async (id) => {
			if (failing) throw new ApiError('control-store operation failed', 500);
			return lines(id);
		});
		await pass(300);
		await pass(3000);
		const early = view.followRes.error;
		await pass(6000);
		const shownAfter = view.followRes.error;
		failing = false;
		await pass(5000);
		expect({ early, shownAfter, cleared: view.followRes.error, lines: view.output.length }).toEqual({
			early: null,
			shownAfter: 'control-store operation failed',
			cleared: null,
			lines: 1
		});
		stop();
	});

	it('opens the waiting run when a named launch joins it', async () => {
		trackLaunch(RUN, { what: 'run', at: Date.now(), back: '/plan' }, Promise.resolve({ applied: false, run_id: 'waiting' }));
		const { open, stop } = page(async (id) => lines(id), () => null);
		await pass(10);
		expect(open).toHaveBeenCalledWith('/runs/waiting');
		expect(launches.has(RUN)).toBe(false);
		stop();
	});

	it('reads an accepted launch without a feed signal and retires its card', async () => {
		let accept!: () => void;
		const start = new Promise<void>((resolve) => { accept = resolve; });
		trackLaunch(RUN, { what: 'run', at: Date.now(), back: '/plan' }, start);
		let found = false;
		const { view, stop } = page(async (id) => lines(id), () => found ? detailOf() : null);
		await pass(10);
		expect(launches.get(RUN)?.started).toBe(false);
		found = true;
		accept();
		await pass(10);
		expect(view.detail?.run.id).toBe(RUN);
		expect(launches.has(RUN)).toBe(false);
		stop();
	});

	it('shows a run launched from this page that the server cannot find yet as starting, not as an error', async () => {
		trackLaunch(RUN, { what: 'run', at: Date.now(), back: '/plan' }, Promise.resolve());
		let found = false;
		const { view, shown, stop } = page(async (id) => {
			if (!found) throw new ApiError('run not found', 404);
			return lines(id);
		});
		await pass(300);
		await pass(10_000);
		const starting = { notice: view.followNotice, error: view.followRes.error };
		found = true;
		await pass(5000);
		expect({ starting, after: view.followNotice, shown }).toEqual({ starting: { notice: { kind: 'starting' }, error: null }, after: null, shown: [null] });
		stop();
	});

	it('reads a rerun the host cannot find yet again as starting, instead of calling it missing', async () => {
		noteLaunched(RUN);
		let found = false;
		const { view, stop } = page(
			async (id) => {
				if (!found) throw new ApiError('run not found', 404);
				return lines(id);
			},
			() => (found ? detailOf() : null)
		);
		await pass(300);
		await pass(4000);
		const starting = { starting: view.starting, notice: view.followNotice, error: view.detailRes.error, missing: view.detailRes.error === null && !view.detailRes.loading && !view.detailRes.data };
		found = true;
		await pass(6000);
		expect({ starting, run: view.detailRes.data?.run.id, notice: view.followNotice, still: view.starting }).toEqual({ starting: { starting: true, notice: { kind: 'starting' }, error: null, missing: false }, run: RUN, notice: null, still: false });
		stop();
	});

	it('shows a refusal at once and drops what the log showed', async () => {
		let refused = false;
		const { view, stop, signal } = page(async (id) => {
			if (refused) throw new ApiError('You may not view this run', 403);
			return lines(id);
		});
		await pass(300);
		const before = view.output.length;
		refused = true;
		signal(`run:${RUN}`);
		view.followRes.refresh();
		await pass(300);
		expect({ before, error: view.followRes.error, data: view.followRes.data }).toEqual({ before: 1, error: 'You may not view this run', data: undefined });
		stop();
	});

	it("keeps a group's other job runs' logs when one job run's read fails, and names it once it has failed a while", async () => {
		const { view, stop } = page(
			async (id) => {
				if (id === 'run-b') throw new ApiError('control-store operation failed', 500);
				return lines(id);
			},
			detailOf([aRun('run-a', 'staging'), aRun('run-b', 'marts')])
		);
		await pass(300);
		await pass(1000);
		const soon = { error: view.followRes.error, notice: view.followNotice, lines: view.output.map((l) => l.text) };
		await pass(10_000);
		expect({ soon, later: view.followNotice }).toEqual({
			soon: { error: null, notice: null, lines: ['run-1 line', 'run-a line'] },
			later: { kind: 'partial', parts: [{ runId: 'run-b', part: 'log', message: 'control-store operation failed' }] }
		});
		stop();
	});

	it("shows a run's events when its output read failed, and names the output once it has failed a while", async () => {
		const { view, stop } = page(async (id) => ({ ...lines(id), lines: [], events: [{ id: 'e1', runId: id, type: 'run_started', occurredAt: '2026-12-26T06:00:00Z', nodeKey: null, message: null }] as never[], failed: [{ part: 'output', message: 'output store unreachable' }] }));
		await pass(300);
		const events = view.events.length;
		await pass(10_000);
		expect({ events, error: view.followRes.error, notice: view.followNotice }).toEqual({
			events: 1,
			error: null,
			notice: { kind: 'partial', parts: [{ runId: RUN, part: 'output', message: 'output store unreachable' }] }
		});
		stop();
	});

	it('reads a failed output again on a quiet run, and clears the note once it comes', async () => {
		let outputBack = false;
		const { view, stop } = page(async (id) => (outputBack ? lines(id) : { ...lines(id), lines: [], failed: [{ part: 'output', message: 'output store unreachable' }] }));
		await pass(10_000);
		const named = view.followNotice?.kind;
		outputBack = true;
		await pass(6000);
		expect({ named, notice: view.followNotice, output: view.output.length }).toEqual({ named: 'partial', notice: null, output: 1 });
		stop();
	});

	it('stops asking for a failed part once the page closes, even with a read under way', async () => {
		let reads = 0;
		let release: () => void = () => {};
		const { stop } = page(async (id) => {
			reads += 1;
			if (reads === 2) await new Promise<void>((resolve) => (release = resolve));
			return { ...lines(id), failed: [{ part: 'output', message: 'output store unreachable' }] };
		});
		await pass(2000);
		const atClose = reads;
		stop();
		release();
		await pass(30_000);
		expect({ heldOpen: atClose >= 2, readsAfterClose: reads - atClose }).toEqual({ heldOpen: true, readsAfterClose: 0 });
	});
});
