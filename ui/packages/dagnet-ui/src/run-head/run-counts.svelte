<script lang="ts">
	import { COLOUR, JOB_LOUD, jobFigures, pick as pickOf, type Fig } from './figures';
	import Summary from './run-summary.svelte';
	import { COUNT_FILTERS, type CountFilter, type CountsView, type NodeCounts } from './node-counts';
	import type { RowState } from '../run-tree/run-tree';
	import { memberOutcomes } from '../run-tree/job-outcomes';
	import { latestAttempts } from '../run-tree/members';

	// The line under a run's title: a group's jobs by outcome, and its nodes as failed, warnings, running, skipped,
	// not run, waiting and built. Each node count writes its words into the log's filter and takes them out again,
	// and narrows the tree to its state; it reads as pressed whenever the filter holds them. `counts` are the
	// product's node counts (`nodeCounts`, or its own), `extra` counts it adds after the failures, such as failed
	// audits, and `done` replaces "built" for runs that do something else to their nodes.
	type Props = { view: CountsView; counts: NodeCounts; extra?: (fig: typeof nodeFig) => Fig[]; done?: (fig: typeof nodeFig) => Fig[] };
	let { view, counts: s, extra, done }: Props = $props();

	const members = $derived(view.detail?.children ?? []);
	/** Jobs, not attempts: a retried job counts once. */
	const jobTotal = $derived(latestAttempts(members).length);
	const live = $derived(view.active);
	const quiet = $derived(members.length > 0);

	const pick = (figs: Fig[], loud: string[], doneKeys: string | string[]) => pickOf(figs, loud, doneKeys, quiet, live);

	const outcomes = $derived(memberOutcomes(members, view.queued));
	/** Ready jobs that retry a failed attempt, beside the ready count. */
	const readyRetries = $derived([...(view.queued?.values() ?? [])].filter((q) => !q.upstream && !q.notBefore && q.retry).length);
	/** Jobs holding a task process now, told on the running count's hover; the location's task process limit isn't reported. */
	const taskProcesses = $derived(live ? latestAttempts(members).filter((r) => r.status === 'running' || r.status === 'launched' || r.status === 'unresponsive').length : null);
	const allJobFigs = $derived(jobFigures(outcomes, readyRetries, taskProcesses, view.jobFilter, (outcome) => (view.jobFilter = outcome)));
	const jobFigs = $derived(pick(allJobFigs, JOB_LOUD, 'succeeded'));

	/** The tree state each node count narrows the run's tree to as well. */
	const TREE: Record<string, RowState> = { failed: 'failed', running: 'running', skipped: 'skipped', not_run: 'not_run', waiting: 'waiting', built: 'built' };
	function nodeFig(key: string, count: number, word: string, filter: CountFilter, tone: Fig['tone'], colour: string, note?: string): Fig {
		const on = view.logHolds(filter.text);
		return {
			key,
			n: count,
			word,
			tone,
			colour,
			note,
			on,
			toggle: () => {
				view.toggleLog(filter.text);
				if (TREE[key]) view.treeFilter = on ? null : TREE[key];
			},
			title: on ? `Take ${filter.text} out of the log filter` : `Filter the log: ${filter.text}`
		};
	}
	const doneFigs = $derived(done ? done(nodeFig) : [nodeFig('built', s.built, 'built', COUNT_FILTERS.built, undefined, COLOUR.ok)]);
	const extraFigs = $derived(extra ? extra(nodeFig) : []);
	const allNodeFigs = $derived([
		nodeFig('failed', s.failed, 'failed', COUNT_FILTERS.failed, 'err', COLOUR.err),
		...extraFigs.filter((f) => f.tone === 'err'),
		nodeFig('warned', s.warned, s.warned === 1 ? 'warning' : 'warnings', COUNT_FILTERS.warnings, 'warn', done ? COLOUR.warn : COLOUR.none),
		nodeFig('running', s.running, 'running', COUNT_FILTERS.running, 'run', COLOUR.run),
		nodeFig('skipped', s.skipped, 'skipped', COUNT_FILTERS.skipped, 'muted', COLOUR.muted),
		nodeFig('not_run', s.notRun, 'not run', COUNT_FILTERS.notRun, 'muted', COLOUR.muted),
		...extraFigs.filter((f) => f.tone !== 'err'),
		nodeFig('waiting', s.waiting, 'waiting', COUNT_FILTERS.waiting, 'muted', COLOUR.none),
		...doneFigs
	]);
	const nodeFigs = $derived(pick(allNodeFigs, ['failed', ...extraFigs.filter((f) => f.tone === 'err').map((f) => f.key), 'warned', 'not_run', 'running'], doneFigs.map((f) => f.key)));
</script>

<Summary jobs={members.length ? { total: jobTotal, figs: jobFigs, bar: allJobFigs } : null} nodes={{ total: view.countedNodes.length, figs: nodeFigs, bar: allNodeFigs }} {live} />
