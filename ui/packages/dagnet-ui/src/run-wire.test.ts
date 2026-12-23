import { describe, expect, it } from 'vitest';
import { RUN_WINDOW, runRowPageOver, toRun, type RunListingWire, type RunWire } from './run-wire';

const run = (id: number, status: RunWire['status'], parent: string | null = null): RunWire => ({
	run_id: `run-${id}`,
	target: 'local',
	snapshot_id: 'snapshot',
	kind: 'job',
	origin: 'schedule',
	parent_run_id: parent,
	root_run_id: `run-${id}`,
	requested_by: id === 1 ? 'principal:7' : 'system:scheduler',
	requester_name: id === 1 ? 'Ada' : null,
	trigger_name: 'nightly',
	priority: 0,
	status,
	queued_at: `2026-12-23T10:00:${String(60 - id).padStart(2, '0')}Z`,
	node_counts_json: { success: 2, failed: 1, not_run: 1 }
});

describe('runRowPageOver', () => {
	it('pages the matching top-level runs, and asks for one more window once a full window runs out', () => {
		const full: RunListingWire = { runs: [run(1, 'failed'), run(2, 'success', 'run-1'), ...Array.from({ length: RUN_WINDOW - 2 }, (_, i) => run(i + 3, 'success'))], unreadable: [] };
		const first = runRowPageOver([full], 'loc', { tab: 'failed', limit: 5 }, toRun);
		expect(first.rows.map((row) => row.run.id)).toEqual(['run-1']);
		expect(first.rows[0].run.childRunCount).toBe(1);
		expect(first.rows[0].rerunFromFailureCount).toBe(2);
		expect(first.rows[0].run.requestedBy).toEqual({ kind: 'user', name: '7', displayName: 'Ada' });
		expect(first.nextCursor).toBe('1+1');
	});

	it('ends the pages when the last window was not full', () => {
		const partial: RunListingWire = { runs: [run(1, 'success'), run(2, 'queued')], unreadable: [{ run_id: 'run-9', queued_at: '2026-12-23T09:00:00Z', error: 'bad row' }] };
		const page = runRowPageOver([partial], 'loc', { tab: 'active' }, toRun);
		expect(page.rows.map((row) => row.run.requestedBy.kind)).toEqual(['scheduler']);
		expect(page.unreadable).toEqual([{ id: 'run-9', queuedAt: '2026-12-23T09:00:00Z', error: 'bad row' }]);
		expect(page.nextCursor).toBeNull();
	});
});
