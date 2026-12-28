import { describe, expect, it } from 'vitest';
import type { Run, RunEdge, RunNode } from '../runs';
import { skipCauses } from './skips';

const node = (nodeKey: string, status: RunNode['status'], extra: Partial<RunNode> = {}) => ({ nodeKey, status, runId: 'r', skippedBecauseOf: null, ...extra }) as RunNode;

describe('why a node was skipped', () => {
	const failed = node('asset:raw_orders', 'failed');
	const middle = node('asset:clean_orders', 'skipped', { skippedBecauseOf: { nodeKey: 'asset:raw_orders', runId: 'r', jobKey: null } });
	const last = node('asset:orders', 'skipped', { skippedBecauseOf: { nodeKey: 'asset:raw_orders', runId: 'r', jobKey: null } });
	const edges: RunEdge[] = [
		{ from: 'asset:raw_orders', to: 'asset:clean_orders' },
		{ from: 'asset:clean_orders', to: 'asset:orders' }
	];

	it('names the failure under it, and the skipped node between it and a failure further up', () => {
		const skipCause = skipCauses([failed, middle, last], edges);
		expect([skipCause(middle), skipCause(last), skipCause(failed)]).toEqual(['skipped: raw_orders failed', 'skipped: clean_orders was skipped (after raw_orders failed)', null]);
	});

	it("says a cause in another job did not run by that job's attempt the skip names, whichever attempt comes first", () => {
		// load's first attempt failed raw; its retry stopped before raw ran; stage's skip names the retry.
		const first = node('asset:raw', 'failed', { runId: 'load1' });
		const retry = node('asset:raw', 'not_run', { runId: 'load2' });
		const skip = node('asset:stg', 'skipped', { runId: 'stage', skippedBecauseOf: { nodeKey: 'asset:raw', runId: 'load2', jobKey: 'load_job' } });
		const runs = [{ id: 'load2', statusReason: 'task process stopped' }] as Run[];
		const said = (all: RunNode[]) => skipCauses(all, [{ from: 'asset:raw', to: 'asset:stg' }], runs)(skip);
		expect([said([retry, first, skip]), said([first, retry, skip])]).toEqual(['skipped: raw did not run in load_job', 'skipped: raw did not run in load_job']);
		expect(skipCauses([retry], [], runs)(retry)).toBe('not run: task process stopped');
	});

	it("says a node of an attempt that failed before building didn't run because of that failure, not the task process's end line", () => {
		const retry = node('asset:stg', 'not_run', { runId: 'load2' });
		const stopped = 'task process stopped; physical exit or absence confirmed';
		const runs = [{ id: 'load2', memberAttempt: 2, statusReason: stopped, failure: { phase: 'task_process_start', code: 'AssetDiscoveryError', message: stopped, help: null } }] as Run[];
		expect(skipCauses([retry], [], runs)(retry)).toBe("not run: attempt 2 couldn't start: AssetDiscoveryError");
	});

	it("says a node that never ran under a refused command didn't run because of the command's words, not its error's code", () => {
		const unrun = node('asset:orders_by_day', 'not_run', { runId: 'run' });
		const refusal = "--start-cursor/--end-cursor set a cursor window, but asset 'raw_orders' declares no cursor, so the window would not apply to it";
		const failure = { phase: 'build', code: 'InputError', message: refusal, help: 'declare a cursor on the asset' } as const;
		expect(skipCauses([unrun], [], [{ id: 'run', statusReason: refusal, failure }] as Run[])(unrun)).toBe(`not run: ${refusal}`);
		expect(skipCauses([unrun], [], [{ id: 'run', memberAttempt: 2, statusReason: refusal, failure }] as Run[])(unrun)).toBe(`not run: attempt 2: ${refusal}`);
	});
});
