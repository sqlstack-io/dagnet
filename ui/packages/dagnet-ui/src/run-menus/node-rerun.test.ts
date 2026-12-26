import { describe, expect, it } from 'vitest';
import { downstreamInRun, nodeRerunChoices } from './node-rerun';

describe('rerunning picked nodes of a run', () => {
	it('finds the run’s nodes downstream, through nodes outside the run, without the starting ones', () => {
		const edges = [
			{ from: 'a', to: 'b' },
			{ from: 'b', to: 'outside' },
			{ from: 'outside', to: 'c' },
			{ from: 'c', to: 'a' },
			{ from: 'z', to: 'a' }
		];
		expect(downstreamInRun(['a'], edges, new Set(['a', 'b', 'c', 'z']))).toEqual(['b', 'c']);
	});

	const nodes = [
		{ nodeKey: 'a', status: 'failed' as const },
		{ nodeKey: 'b', status: 'success' as const },
		{ nodeKey: 'c', status: 'skipped' as const },
		{ nodeKey: 'd', status: 'warn' as const }
	];
	const edges = [
		{ from: 'a', to: 'b' },
		{ from: 'b', to: 'c' },
		{ from: 'c', to: 'x' }
	];

	it('starts From failure at what didn’t succeed, and counts the nodes that built fine each choice reruns', () => {
		const [failure, selected, only] = nodeRerunChoices(['d', 'a', 'x'], nodes, edges);
		expect(failure).toMatchObject({ key: 'from_failure', from: ['a'], downstream: true, nodes: ['a', 'b', 'c'], succeeded: 1 });
		expect(selected).toMatchObject({ key: 'from_selected', from: ['a', 'd'], nodes: ['a', 'b', 'c', 'd'], succeeded: 2 });
		expect(only).toMatchObject({ key: 'selected_only', from: ['a', 'd'], downstream: false, nodes: ['a', 'd'], succeeded: 1 });
	});

	it('offers no From failure when every picked node built, or is still under way', () => {
		expect(nodeRerunChoices(['b', 'd'], nodes, edges).map((c) => c.key)).toEqual(['from_selected', 'selected_only']);
		const live = [{ nodeKey: 'a', status: 'running' as const }, { nodeKey: 'b', status: 'pending' as const }];
		expect(nodeRerunChoices(['a', 'b'], live, edges)).toMatchObject([{ key: 'from_selected', succeeded: 0 }, { key: 'selected_only', succeeded: 0 }]);
	});
});

describe('what each rerun choice says it includes', () => {
	// A job with 2 failed, 2 skipped and 2 built nodes, and one node downstream in another job.
	const nodes = [
		{ nodeKey: 'f1', status: 'failed' as const, jobKey: 'orders' },
		{ nodeKey: 'f2', status: 'failed' as const, jobKey: 'orders' },
		{ nodeKey: 's1', status: 'skipped' as const, jobKey: 'orders' },
		{ nodeKey: 's2', status: 'skipped' as const, jobKey: 'orders' },
		{ nodeKey: 'b1', status: 'success' as const, jobKey: 'orders' },
		{ nodeKey: 'b2', status: 'success' as const, jobKey: 'orders' },
		{ nodeKey: 'report', status: 'skipped' as const, jobKey: 'reports' }
	];
	const edges = [
		{ from: 'f1', to: 's1' },
		{ from: 'f2', to: 's2' },
		{ from: 's2', to: 'report' }
	];
	const picked = ['f1', 'f2', 's1', 's2', 'b1', 'b2'];

	it('counts skipped nodes as failure, names the other jobs reached, and says how many already succeeded', () => {
		const [failure, selected, only] = nodeRerunChoices(picked, nodes, edges);
		expect(failure).toMatchObject({ label: 'From failure', nodes: ['f1', 'f2', 'report', 's1', 's2'], otherJobs: ['reports'], detail: ["What didn't succeed, plus downstream", 'none already succeeded'] });
		expect(selected).toMatchObject({ label: 'From selected', nodes: [...picked, 'report'].sort(), otherJobs: ['reports'], detail: ['All selected, plus downstream', '2 already succeeded'] });
		expect(only).toMatchObject({ label: 'Selected only', nodes: [...picked].sort(), otherJobs: [], detail: ['Only the selected nodes', '2 already succeeded · downstream not updated'] });
	});
});
