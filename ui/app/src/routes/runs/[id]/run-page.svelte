<script lang="ts">
	// DagNet's run page (@sqlstack/dagnet-ui/run-page/run-view.svelte): the header, a group run's root causes, the tree,
	// the Log tab and the node's panel. `dgn server` doesn't draw a run's lineage or change runs yet.
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import RootCauses from '@sqlstack/dagnet-ui/run-head/root-causes.svelte';
	import RunHeader from '@sqlstack/dagnet-ui/run-head/run-header.svelte';
	import { runFacts } from '@sqlstack/dagnet-ui/run-head/facts';
	import NodeDrawer from '@sqlstack/dagnet-ui/run-drawers/node-drawer.svelte';
	import { skipCauses } from '@sqlstack/dagnet-ui/run-drawers/skips';
	import RunView from '@sqlstack/dagnet-ui/run-page/run-view.svelte';
	import type { RunViewHost } from '@sqlstack/dagnet-ui/run-page/run-view';
	import type { RunPageSelection } from '@sqlstack/dagnet-ui/run-page/host';
	import { runState } from '@sqlstack/dagnet-ui/run-page/state.svelte';
	import type { DetailsProvenance } from '@sqlstack/dagnet-ui/run-drawers/details-drawer';
	import LogTab from '@sqlstack/dagnet-ui/run-pane/log-tab.svelte';
	import Pane from '@sqlstack/dagnet-ui/run-pane/run-tabs.svelte';
	import type { LogPart } from '@sqlstack/dagnet-ui/run-pane/log';
	import { jobTree, runTree } from '@sqlstack/dagnet-ui/run-tree/run-tree';
	import { rootCauses } from '@sqlstack/dagnet-ui/run-tree/job-outcomes';
	import { runTerms } from '@sqlstack/dagnet-ui/run-tree/run-terms';
	import type { Run, RunNode } from '@sqlstack/dagnet-ui/runs';
	import { to } from '$lib/app';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { jobRuns } from '$lib/jobs';
	import { RUN_CHANGES_REFUSED, follower, runPageClient, type DagDetail, type DagEvent } from '$lib/run-page';
	import { DETAILS_DRAWER, LOG_TAB, NODE_DRAWER, NODE_MENU, TREE_VIEW, clock, jobDrawer, logParts, type DagLine } from '$lib/run-log.svelte';

	let { runId }: { runId: string } = $props();

	const app = {
		get scope() {
			return place.scope;
		},
		get now() {
			return clock.now;
		},
		snapshot: null,
		// dgn server checks view on each read it answers, so the page asks for every node's error and shows a refusal.
		can: (capability: string) => capability === 'view.evidence',
		client: runPageClient
	};
	const NO_CATALOG = new Map<string, { path: string; tags?: string[] }>();
	const TREE_HOST = { folderOf: () => '', canSelectByPath: () => false };

	const HOST: RunViewHost<Run, RunNode, DagEvent, DetailsProvenance> = {
		app,
		demo: false,
		to,
		tree: TREE_VIEW,
		jobDrawer: jobDrawer((jobKey, limit) => createResource(async (scope) => (await jobRuns(scope, jobKey())).slice(0, limit), ['runs'])),
		detailsDrawer: DETAILS_DRAWER,
		nodeMenu: NODE_MENU,
		keys: { groupSplit: 'dagnet.run.groupSplit', jobSplit: 'dagnet.run.jobSplit', treeColumn: 'dagnet.run.treeColumn' },
		doneWord: () => 'built',
		preparation: () => null,
		preparations: () => new Map()
	};

	const follow = follower();
	// svelte-ignore state_referenced_locally
	const core = runState<Run, RunNode, DagDetail, 'build', DagEvent, Awaited<ReturnType<typeof follow>>, RunPageSelection, 'log'>(
		{
			app,
			resource: (load, topics) => createResource((scope) => load(runPageClient, scope), topics ?? []),
			selection: (initial) => {
				const s = $state({ select: initial.select, exclude: initial.exclude, keys: null });
				return s;
			},
			open: (path) => goto(to(path)),
			workOf: () => 'build',
			errorMessage: (error) => (error instanceof Error ? error.message : String(error)),
			noErrorText: 'you may not view node error text here',
			asked: 'its worker was told to stop'
		},
		runId,
		(id, ended) => follow(place.scope!, id, ended)
	);
	// The page's state with the one action the app adds, a rerun of the picked nodes, which dgn server refuses.
	// The core's members are copied as they are defined, getters included: a spread would read each once, here.
	const view = Object.defineProperties({}, { ...Object.getOwnPropertyDescriptors(core), rerunSelection: { value: () => Promise.reject(new Error(RUN_CHANGES_REFUSED)) } }) as typeof core & { rerunSelection: () => Promise<never> };
	const linkedNode = page.url.searchParams.get('node');
	if (linkedNode) view.openDrawer(linkedNode);

	const detail = $derived(view.detail);
	const isGroup = $derived(!!detail?.children.length);
	const tree = $derived(!detail ? [] : isGroup ? runTree(detail.children, view.currentNodes, NO_CATALOG, TREE_HOST) : jobTree(runId, view.currentNodes, NO_CATALOG, TREE_HOST));
	const terms = $derived(runTerms(view.currentNodes, view.countedNodes, tree, () => undefined, runId, view.active, () => ''));
	const facts = $derived(view.run ? runFacts(view.run, { work: null, selected: null, narrowed: [], retried: 0, versions: [], versionsTitle: '' }) : []);

	// The Log tab: one part per run, every node's outcome line among its events and what it printed.
	const held = new Map<string, LogPart<DagEvent, RunNode, DagLine>>();
	const skipCause = $derived(skipCauses(view.nodes, view.edges));
	const parts = $derived(logParts(view.runLogs, { nodes: view.nodes, skipCause, edges: view.edges }, held));
	const logCount = $derived(parts.reduce((sum, p) => sum + p.length, 0));
	let printed = $state(false);
</script>

<RunView host={HOST} {view} {runId} {tree} grouped {terms} tagsOf={() => []} hasBottom launch={undefined} onback={() => goto(to('/runs'))}>
	{#snippet header()}
		<RunHeader
			run={view.run}
			{runId}
			loadError={view.detailRes.error}
			missing={view.detailRes.error === null && !view.detailRes.loading && !detail}
			selection={[]}
			{facts}
			active={view.active}
			{clock}
			{to}
			cancel={{ title: RUN_CHANGES_REFUSED, disabled: true, requested: false, armed: false, busy: false, go: () => {}, disarm: () => {} }}
			details={{ open: view.showDetails, title: 'Where and how this run ran', toggle: () => view.toggleDetails() }}
			actionError={null}
		>
			<span class="faint">{view.nodes.length} nodes</span>
		</RunHeader>
	{/snippet}
	{#snippet failure()}
		{#if detail?.rootFailures.length}
			<RootCauses causes={rootCauses(detail.children, detail.rootFailures, view.nodes)} {clock} onopen={(id) => goto(to(`/runs/${id}`))} onmore={() => view.openDrawer(null)} onblocked={() => {}} />
		{/if}
	{/snippet}
	{#snippet notices()}{/snippet}
	{#snippet toolbar(leading)}<div class="toolbar">{@render leading()}</div>{/snippet}
	{#snippet graph()}<p class="faint graph">dgn server doesn't draw a run's lineage yet.</p>{/snippet}
	{#snippet tabs()}
		<Pane tabs={[{ value: 'log', label: 'Log', count: logCount }]} tab="log" log="log" onshowall={() => {}} {logCount} logQuery={view.logQuery} {printed} active={view.active} memory={view.memory}>
			<LogTab host={LOG_TAB} {parts} grouped={isGroup} runId={view.run?.id ?? runId} bind:printed bind:query={view.logQuery} memory={view.memory} runTerms={terms} onnode={(key) => view.focusNode(key, 'log')} onopenfailure={(n) => view.loadNodeErrors([n])} onshownfailures={(ns) => view.loadNodeErrors(ns)} />
		</Pane>
	{/snippet}
	{#snippet nodeDrawer()}
		{@const n = view.currentNodes.find((x) => x.nodeKey === view.drawer)}
		{#if n}<NodeDrawer host={NODE_DRAWER} {view} node={n} />{/if}
	{/snippet}
</RunView>

<style>
	.faint {
		color: var(--muted-foreground);
	}
	.graph {
		padding: 16px 24px;
		font-size: 13px;
	}
	.toolbar {
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 6px 24px;
		border-bottom: 1px solid var(--border);
	}
</style>
