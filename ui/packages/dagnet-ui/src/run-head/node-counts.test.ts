import { describe, expect, it } from 'vitest';
import type { RunNodeStatus } from '../node-status';
import { nodeCounts } from './node-counts';

const nodes = (...statuses: RunNodeStatus[]) => statuses.map((status) => ({ status }));

describe('nodeCounts', () => {
	it('counts a warning as built and a cancelled node as not run', () => {
		expect(nodeCounts(nodes('success', 'warn', 'warn', 'failed', 'skipped', 'cancelled', 'not_run', 'running'), false)).toEqual({
			built: 3,
			warned: 2,
			failed: 1,
			skipped: 1,
			notRun: 2,
			running: 1,
			waiting: 0
		});
	});

	it('counts a pending node as waiting while the run goes, and as not run once it ended', () => {
		const pending = nodes('pending', 'pending', 'success');
		expect(nodeCounts(pending, true)).toMatchObject({ waiting: 2, notRun: 0, built: 1 });
		expect(nodeCounts(pending, false)).toMatchObject({ waiting: 0, notRun: 2, built: 1 });
	});
});
