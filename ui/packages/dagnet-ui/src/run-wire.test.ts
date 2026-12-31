import { describe, expect, it } from 'vitest';
import { RUN_WINDOW, queueEntriesOf, runRowPageOver, toRun, type RunListingWire, type RunWire } from './run-wire';
import { schedulerEventType, schedulerFact } from './runs';

it('reads and filters process loss under the stored scheduler event key', () => {
	expect(schedulerFact('run_worker_lost')).toBe('run_process_lost');
	expect(schedulerEventType('run_process_lost')).toBe('run_worker_lost');
	expect(schedulerFact('run_queued')).toBe('queued');
	expect(schedulerEventType('queued')).toBe('run_queued');
	expect(schedulerFact('run_finished')).toBeUndefined();
	expect(schedulerEventType('run_finished')).toBe('run_finished');
});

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
	it('keeps the skipped publication and the member that retried', () => {
		const skip = { generation: 7, job_key: 'orders', reason_code: 'group_retry', message: 'The group started on another checkout.' };
		expect(toRun({ ...run(1, 'success'), kind: 'job_group', skipped_versions: [skip] }, 'loc', 2).skippedVersions).toEqual([
			{ generation: 7, job: 'orders', reason: 'group_retry', message: skip.message }
		]);
	});

	it('filters by publication name and shows its generation rather than the target sequence', () => {
		const branch = { ...run(2, 'success'), snapshot_name: 'review', queued_generation: 1, name_generation: 2, snapshot_generation: 19, git_branch: 'orders', git_dirty: true };
		const listing = { runs: [run(1, 'success'), branch], unreadable: [] };
		const page = runRowPageOver([listing], 'loc', { filter: { snapshotNames: ['review'] } }, toRun);
		expect(page.rows.map((row) => row.run)).toMatchObject([{ id: 'run-2', snapshotName: 'review', queuedGeneration: 1, snapshotGeneration: 2, gitBranch: 'orders', gitDirty: true }]);
	});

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

describe('queueEntriesOf', () => {
	it('keeps claim order, drops runs that started meanwhile and never names a run elsewhere', () => {
		const entries = queueEntriesOf(
			[
				{ ...run(1, 'queued'), queue: { position: 1, waits: [{ kind: 'job_concurrency_limit_full', job_concurrency_limit: 'warehouse', holders: ['held'] }] } },
				run(2, 'queued'),
				{
					...run(3, 'queued'),
					queue: {
						position: 2,
						waits: [
							{ kind: 'earlier_run', run_id: null, job_concurrency_limit: 'warehouse' },
							{ kind: 'upstream_job', run_id: 'stage', job_key: 'staging' },
							{ kind: 'upstream_job', run_id: 'retry', job_key: 'partner_export', attempt: 2 },
							{ kind: 'not_before', time: '06:00', timezone: 'UTC', due_at: '2026-12-23T05:00:00Z' }
						]
					}
				}
			],
			'loc',
			toRun
		);
		expect(entries.map((q) => [q.run.id, q.position])).toEqual([
			['run-1', 1],
			['run-3', 2]
		]);
		expect(entries[0].waits).toEqual([{ kind: 'job_concurrency_limit_full', jobConcurrencyLimit: 'warehouse', holders: ['held'] }]);
		expect(entries[1].waits).toEqual([
			{ kind: 'earlier_run', runId: null, jobConcurrencyLimit: 'warehouse' },
			{ kind: 'upstream_job', runId: 'stage', jobKey: 'staging', attempt: null },
			{ kind: 'upstream_job', runId: 'retry', jobKey: 'partner_export', attempt: 2 },
			{ kind: 'not_before', time: '06:00', timezone: 'UTC', dueAt: '2026-12-23T05:00:00Z' }
		]);
	});
});
