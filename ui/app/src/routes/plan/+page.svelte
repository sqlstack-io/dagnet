<script lang="ts">
	// Every Run button opens this page with its command. A command is a run of one published job, narrowed by
	// selectors (`dgn build --select job:<name>,<selector>`); the server answers what it would build now, on which
	// generation of the snapshot, and the waiting run it would join. Nothing is queued until Run is pressed.
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import ListFilterIcon from '@lucide/svelte/icons/list-filter';
	import PlayIcon from '@lucide/svelte/icons/play';
	import SquareTerminalIcon from '@lucide/svelte/icons/square-terminal';
	import WorkflowIcon from '@lucide/svelte/icons/workflow';
	import { trackLaunch } from '@sqlstack/dagnet-ui/launches.svelte';
	import GraphBoundary from '@sqlstack/dagnet-ui/lineage/graph-boundary.svelte';
	import ScopeGraph from '@sqlstack/dagnet-ui/lineage/scope-graph.svelte';
	import { noOwnPlan, type PageJob } from '@sqlstack/dagnet-ui/plan-page/host';
	import PlanEmpty from '@sqlstack/dagnet-ui/plan-page/plan-empty.svelte';
	import PlanView from '@sqlstack/dagnet-ui/plan-page/plan-view.svelte';
	import { planState } from '@sqlstack/dagnet-ui/plan-page/state.svelte';
	import { shortRunId } from '@sqlstack/dagnet-ui/run-id';
	import Topbar from '$lib/components/app-topbar.svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import { plural } from '@sqlstack/ui-kit/counts';
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import { WINDOW_ABOVE, type TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import { formatAgo } from '@sqlstack/ui-kit/time';
	import { appPath, PRODUCT, to } from '$lib/app';
	import { useCatalog } from '$lib/catalog';
	import { useNow } from '$lib/now.svelte';
	import { place } from '$lib/place.svelte';
	import { assist, BINARY, commandJob, grammar, listPlanJobs, planClient, refusalOf, refusedRange, VALUES_OF, VERBS, type Action, type DagPlan, type Verb } from '$lib/plan';
	import { createResource } from '$lib/resource.svelte';
	import { vocabularyOf } from '$lib/snapshots';


	const now = useNow();
	const jobs = createResource(listPlanJobs, ['jobs', 'snapshot']);
	const catalog = useCatalog();
	/** The location's selection vocabulary with its published jobs, as the command line suggests from it. */
	const vocabulary = createResource(vocabularyOf, ['snapshot']);
	const suggested = $derived.by(() => {
		const v = vocabulary.data;
		if (!v) return null;
		const listed = jobs.data ?? [];
		return {
			snapshotId: v.snapshot_id ?? null,
			tags: v.tags,
			kinds: v.kinds,
			jobs: listed.filter((j) => !j.group).map((j) => ({ value: j.key, count: j.nodes.length })),
			jobGroups: listed.filter((j) => j.group).map((j) => ({ value: j.key, count: j.nodes.length }))
		};
	});
	const nodeList = $derived((catalog.data ?? []).map((n) => ({ key: n.key, kind: n.kind })));
	const client = planClient(() => jobs.data ?? null);

	const core = planState<Verb, Action, DagPlan, never, PageJob, never, ReturnType<typeof noOwnPlan>, never>({
		app: {
			get scope() {
				return place.scope;
			},
			get now() {
				return now.value;
			},
			// A new publication checks and plans the command again.
			get snapshot() {
				return vocabulary.data ? { id: vocabulary.data.snapshot_id ?? '' } : undefined;
			},
			can: (capability) => place.can(capability),
			refusal: (missing) => `Requires ${missing}`,
			client
		},
		resource: (load, topics) => createResource((scope) => load(client, scope), topics ?? []),
		get url() {
			return page.url;
		},
		get path() {
			return appPath(page.url.pathname);
		},
		replaceUrl: (path) => void goto(to(path), { replaceState: true, keepFocus: true, noScroll: true }),
		open: (path) => goto(to(path)),
		binary: BINARY,
		verbs: VERBS,
		parseCommand: grammar.parseCommand,
		commandTokens: grammar.commandTokens,
		withVerb: grammar.withVerb,
		// `job:<name>`, whole or narrowed after a comma; DagNet names a group the same way.
		commandJob,
		adhocDespiteJob: () => false,
		ownPlanKind: () => null,
		jobCommandTokens: () => [],
		ownPlan: noOwnPlan,
		assist: (text, caret, at) => assist(text, caret, { nodes: nodeList, vocabulary: suggested, target: place.scope?.target ?? '', can: (action) => place.can(action), commands: true, now: Date.parse(at.today), cursors: null }),
		cursorsOf: () => null,
		valuesPending: (word) => vocabulary.data === undefined && !vocabulary.error && word.endsWith(':') && word.slice(0, -1) in VALUES_OF,
		refusedRange,
		refusalOf,
		adhocErrorText: (error) => error,
		mergePage: (plan) => plan,
		noBuildPlan: 'The server answered this run with no plan.',
		demo: null,
		newRunId: () => crypto.randomUUID(),
		trackLaunch: (runId, launch, start) => trackLaunch(runId, launch, start)
	});

	let tab = $state<'plan' | 'graph'>('plan');

	const viewHost = {
		binary: BINARY,
		verbs: VERBS,
		demo: false,
		get target() {
			return place.scope?.target ?? '';
		},
		to,
		placeholder: 'dgn build --select job:orders_job',
		withheldVariable: 'Variable',
		withoutNodes: (command: string, keys: string[]) => `${command.trimEnd()} --exclude ${keys.join(' ')}`,
		memberWillRun: () => null
	};

	const nodeColumns: TableColumn[] = [
		{ id: 'node', label: 'Node', minWidth: 200 },
		{ id: 'kind', label: 'Kind', width: '30%' },
		{ id: 'built', label: 'Last built', width: '150px' }
	];
	let expanded = $state.raw<{ keys: string[]; count: number } | null>(null);
	const byKey = $derived(new Map((catalog.data ?? []).map((n) => [n.key, n])));
	const starters = $derived([
		{ label: 'Run a job', about: jobs.data ? `One of ${plural(jobs.data.length, 'job')}, whole or narrowed.` : 'A job, whole or narrowed.', command: 'dgn build --select job:', open: true, icon: WorkflowIcon },
		{ label: 'Build a selection', about: 'Nodes by name, tag or kind, within the job that holds them.', command: 'dgn build --select ', open: true, icon: ListFilterIcon }
	]);
</script>

<Topbar title="Plan" />

<PlanView
	{core}
	host={viewHost}
	{tab}
	tabs={core.shown?.verb ? [{ value: 'plan' as const, label: 'Plan' }, { value: 'graph' as const, label: 'Graph' }] : []}
	wide={tab === 'graph'}
	tabReady={tab === 'graph' && !!catalog.data && core.picked.length > 0}
	onview={(v) => (tab = v)}
>
	{#snippet notice()}{/snippet}
	{#snippet empty()}
		<PlanEmpty binary={BINARY} icon={SquareTerminalIcon} {starters} whole={core.wholeAsk} onstart={core.startFrom} onwhole={() => (core.wholeOk = true)} />
	{/snippet}
	{#snippet ownPlan()}{/snippet}
	{#snippet timings()}{/snippet}
	{#snippet tabBody()}
		{#if tab === 'graph' && catalog.data && core.picked.length}
			<div class="graph"><GraphBoundary><ScopeGraph keys={core.picked} catalog={catalog.data} onselect={() => {}} /></GraphBoundary></div>
		{/if}
	{/snippet}
	{#snippet browser(plan)}
		<p class="facts" data-testid="plan-facts">
			Runs <a class="link mono" href={to(`/jobs/${encodeURIComponent(plan.job)}`)}>{plan.job}</a>{plan.generation !== null ? ` on generation ${plan.generation} of snapshot ${place.snapshot?.name ?? 'default'}` : ''}: {plural(plan.selection.length, 'node')}.
			{#if plan.joins}Joins run <a class="link mono" href={to(`/runs/${plan.joins}`)}>{shortRunId(plan.joins)}</a>, already waiting on the same snapshot, instead of queuing its own.{/if}
		</p>
		{#if Object.values(plan.reuse).some((estimate) => estimate.outcome !== 'build')}
			<p class="facts">Estimates use published history. The worker checks actual inputs, environment and artifact availability at run time.</p>
		{/if}
		{@render nodeTable(plan.selection, plan)}
	{/snippet}
	{#snippet nodes()}{@render nodeTable(core.picked)}{/snippet}
	{#snippet run(button)}
		<Button variant={button.ready ? 'default' : 'outline'} size="bar" disabled={button.disabled || button.busy} title={button.reason ?? button.hint} onclick={button.onclick}><PlayIcon class="size-3.5 fill-current stroke-none" />{button.label ?? 'Run'}</Button>
	{/snippet}
</PlanView>

{#snippet nodeTable(keys: string[], plan?: DagPlan)}
	<!-- Requests wrap to different heights. Grow these tables in batches so paging never skips a row. -->
	{@const sized = plan && [plan.resources, plan.inputs, plan.reuse].some((values) => Object.keys(values).length > 0)}
	{@const count = expanded?.keys === keys ? expanded.count : WINDOW_ABOVE}
	<DataTable class="static compact" embedded columns={nodeColumns} rows={sized ? keys.slice(0, count) : keys} key={(key) => key} rowHeight={32} windowAbove={sized ? keys.length : WINDOW_ABOVE} empty="No nodes selected.">
		{#snippet row(key)}
			{@const node = byKey.get(key)}
			{@const estimate = plan?.reuse[key]}
			<tr>
				<td><a href={to(`/catalog/${encodeURIComponent(key)}`)} class="mono">{key.slice(key.indexOf(':') + 1)}</a>
					{#if plan?.resources[key]}
						<div class="request">{plan.resources[key]}</div>
					{/if}
					{#if estimate}
						<div class="request"><strong>{estimate.outcome === 'likely_reuse' ? 'Likely reuse' : estimate.outcome === 'likely_rebuild' ? 'Likely rebuild' : estimate.outcome === 'build' ? 'Build' : 'Unknown until run'}</strong> · {estimate.reason}{#if estimate.source_run_id} · <a class="link mono" href={to(`/runs/${estimate.source_run_id}`)}>{shortRunId(estimate.source_run_id)}</a>{/if}</div>
					{/if}
					{#each Object.entries(plan?.inputs[key] ?? {}) as [input, scope]}
						<div class="request">{scope === 'outside' ? 'Outside selection' : 'Selected input'}: <a class="link mono" href={to(`/catalog/${encodeURIComponent(input)}`)}>{input}</a></div>
					{/each}
				</td>
				<td class="faint">{node?.kindLine ?? key.slice(0, key.indexOf(':'))}</td>
				<td class="faint">{node?.statusAt ? `built ${formatAgo(node.statusAt, now.value)}` : ''}</td>
			</tr>
		{/snippet}
	</DataTable>
	{#if sized && keys.length > count}
		<Button variant="outline" size="sm" onclick={() => (expanded = { keys, count: count + WINDOW_ABOVE })}>Show more · {plural(keys.length - count, 'node')} not shown</Button>
	{/if}
{/snippet}

<style>
	.request {
		font-size: 12px;
		white-space: pre-line;
		overflow-wrap: anywhere;
	}
	.facts {
		margin: 0 0 10px;
		color: var(--muted-foreground);
		font-size: 12.5px;
	}
	.graph {
		display: grid;
		grid-template-rows: minmax(0, 1fr);
		min-height: 320px;
		flex: 1;
		border: 1px solid var(--border);
		border-radius: var(--radius);
	}
	.mono {
		font-family: var(--font-mono);
		font-size: 11.5px;
	}
	.faint {
		color: var(--sb-text-faint);
		font-size: 12px;
	}
	a:hover {
		color: var(--primary);
	}
</style>
