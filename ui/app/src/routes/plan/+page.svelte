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
	import PlanBrowser from '@sqlstack/dagnet-ui/plan-browser.svelte';
	import type { BrowsedPlan, PlanBrowserHost } from '@sqlstack/dagnet-ui/plan-browser';
	import { planIndex, type PlanRow } from '@sqlstack/dagnet-ui/plan-index';
	import { keyName, type PlanEntry } from '@sqlstack/dagnet-ui/plan';
	import PlanEmpty from '@sqlstack/dagnet-ui/plan-page/plan-empty.svelte';
	import PlanView from '@sqlstack/dagnet-ui/plan-page/plan-view.svelte';
	import { planState } from '@sqlstack/dagnet-ui/plan-page/state.svelte';
	import { shortRunId } from '@sqlstack/dagnet-ui/run-id';
	import Topbar from '$lib/components/app-topbar.svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import { plural } from '@sqlstack/ui-kit/counts';
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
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
	type Group = 'build' | 'reuse' | 'unknown_until_run';
	type Document = BrowsedPlan<Group> & { entries: Record<Group, PlanEntry[]> };
	const groups: [Group, string][] = [['build', 'Build'], ['reuse', 'Reuse'], ['unknown_until_run', 'Unknown until run']];
	const rowKey = (row: PlanRow) => `${row.action}:${row.name}`;
	const browserHost: PlanBrowserHost<Group, Group, Document, PlanEntry, never, never> = {
		binary: BINARY,
		to,
		index: planIndex<Group, Group, Document>({
			groups,
			sections: groups.map(([section]) => ({ section, group: section, counts: 'run', linked: true })),
			parts: groups.map(([key, label]) => ({ key, group: key, label, sections: [key] })),
			planSections: (doc) => groups.map(([section, title]) => ({ section, title, entries: doc.entries[section], changed: false }))
		}),
		// DagNet receives the whole selection and filters it locally.
		withoutRows: (doc) => doc,
		mergePage: (doc) => doc,
		rowLink: (row) => to(`/catalog/${encodeURIComponent(rowKey(row))}`)
	};
	function documentOf(plan: DagPlan): Document {
		const entries: Document['entries'] = { build: [], reuse: [], unknown_until_run: [] };
		for (const key of plan.selection) {
			const outcome = plan.reuse[key]?.outcome;
			const group = outcome === 'likely_reuse' ? 'reuse' : outcome === 'unknown_until_run' ? outcome : 'build';
			entries[group].push({ name: keyName(key), value: key.split(':')[0], detail: [] });
		}
		return { entries, changed: null, warnings: [] };
	}

	const byKey = $derived(new Map((catalog.data ?? []).map((n) => [n.key, n])));
	function rowSummary(row: PlanRow) {
		const node = byKey.get(rowKey(row));
		if (!node?.statusAt) return '';
		const label = node.lastOutcome === 'failed' || node.lastOutcome === 'skipped' ? node.lastOutcome : 'built';
		return `${label} ${formatAgo(node.statusAt, now.value)}`;
	}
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
		{#key plan}
			<PlanBrowser host={browserHost} plan={documentOf(plan)} {rowSummary} section={core.section} onselect={(key) => (core.section = key)}>
				{#snippet rowDetails(row)}
					{@const key = rowKey(row)}
					{@const hash = byKey.get(key)?.definitionHash}
					{@const source = plan.reuse[key]?.source_run_id}
					<div class="request">
						<div>Snapshot: {place.snapshot?.name ?? 'default'}{plan.generation !== null ? ` · generation ${plan.generation}` : ''}</div>
						{#if hash}<div>Definition: <code>{hash}</code></div>{/if}
						{#if source}<div>Compared with <a class="link mono" href={to(`/runs/${source}`)}>{shortRunId(source)}</a></div>{/if}
						{#if plan.resources[key]}<div>{plan.resources[key]}</div>{/if}
						{#each Object.entries(plan.inputs[key] ?? {}) as [input, scope]}
							<div>{scope === 'outside' ? 'Outside selection' : 'Selected input'}: <a class="link mono" href={to(`/catalog/${encodeURIComponent(input)}`)}>{input}</a></div>
						{/each}
					</div>
				{/snippet}
			</PlanBrowser>
		{/key}
		{#if plan.joins}
			<p class="facts">Joins waiting run <a class="link mono" href={to(`/runs/${plan.joins}`)}>{shortRunId(plan.joins)}</a>.</p>
		{/if}
	{/snippet}
	{#snippet nodes()}{@render nodeTable(core.picked)}{/snippet}
	{#snippet run(button)}
		<Button variant={button.ready ? 'default' : 'outline'} size="bar" disabled={button.disabled || button.busy} title={button.reason ?? button.hint} onclick={button.onclick}><PlayIcon class="size-3.5 fill-current stroke-none" />{button.label ?? 'Run'}</Button>
	{/snippet}
</PlanView>

{#snippet nodeTable(keys: string[])}
	<DataTable class="static compact" embedded columns={nodeColumns} rows={keys} key={(key) => key} rowHeight={32} empty="No nodes selected.">
		{#snippet row(key)}
			{@const node = byKey.get(key)}
			<tr>
				<td><a href={to(`/catalog/${encodeURIComponent(key)}`)} class="mono">{key.slice(key.indexOf(':') + 1)}</a></td>
				<td class="faint">{node?.kindLine ?? key.slice(0, key.indexOf(':'))}</td>
				<td class="faint">{node?.statusAt ? `built ${formatAgo(node.statusAt, now.value)}` : ''}</td>
			</tr>
		{/snippet}
	</DataTable>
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
