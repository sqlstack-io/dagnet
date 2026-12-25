<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import PlayIcon from '@lucide/svelte/icons/play';
	import RefreshCwIcon from '@lucide/svelte/icons/refresh-cw';
	import DiscoveredFacts from '@sqlstack/dagnet-ui/discovered-facts.svelte';
	import { shortName } from '@sqlstack/dagnet-ui/discovered-labels';
	import ColumnLineage from '@sqlstack/dagnet-ui/lineage/column-lineage.svelte';
	import GraphBoundary from '@sqlstack/dagnet-ui/lineage/graph-boundary.svelte';
	import ScopedLineage from '@sqlstack/dagnet-ui/lineage/scoped-lineage.svelte';
	import { cardData } from '@sqlstack/dagnet-ui/lineage/catalog-graph';
	import type { ColumnLineage as ColumnLineageData } from '@sqlstack/dagnet-ui/catalog/types';
	import { declaredColumnLineage } from '@sqlstack/dagnet-ui/node-page/declared-lineage';
	import NodeChecks from '@sqlstack/dagnet-ui/node-page/node-checks.svelte';
	import NodeColumns from '@sqlstack/dagnet-ui/node-page/node-columns.svelte';
	import CodePreview from '@sqlstack/dagnet-ui/code-preview.svelte';
	import NodeOverview from '@sqlstack/dagnet-ui/node-page/node-overview.svelte';
	import NodeRuns from '@sqlstack/dagnet-ui/node-page/node-runs.svelte';
	import NodeStatusPanel from '@sqlstack/dagnet-ui/node-page/node-status-panel.svelte';
	import NodeView from '@sqlstack/dagnet-ui/node-page/node-view.svelte';
	import type { NodeColumn } from '@sqlstack/dagnet-ui/node-page/types';
	import Topbar from '$lib/components/app-topbar.svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import { formatAgo, formatMs, formatStamp } from '@sqlstack/ui-kit/time';
	import { PRODUCT, openRow, to } from '$lib/app';
	import { KIND_TABS, useCatalog, VOCABULARY } from '$lib/catalog';
	import { listChecks } from '$lib/checks';
	import { readDiscovered } from '$lib/discovered';
	import { nodeChecks, readNodeCode, readNodeError, readNodeRuns, type NodeCode } from '$lib/nodes';
	import { useNow } from '$lib/now.svelte';
	import { place } from '$lib/place.svelte';
	import { listJobs } from '$lib/jobs';
	import { createResource } from '$lib/resource.svelte';
	import { planHref } from '$lib/plan';

	type Tab = 'overview' | 'columns' | 'code' | 'lineage' | 'collineage' | 'runs' | 'checks';

	const name = $derived(page.params.name ?? '');
	const catalog = useCatalog();
	const checks = createResource(listChecks, ['snapshot', 'runs']);
	const jobs = createResource(listJobs, ['snapshot', 'ticks']);
	const discovered = createResource(readDiscovered, ['snapshot']);
	const runs = createResource((scope) => readNodeRuns(scope, name), ['runs', 'snapshot']);
	const code = createResource((scope) => readNodeCode(scope, name), ['snapshot']);
	/** The file and the lines the node spans in it, as the code previews name them. */
	const codeFile = (c: NodeCode) => `${c.path}:${c.line}–${c.end_line}`;
	const now = useNow();

	const nodes = $derived(catalog.data ?? []);
	/** Undefined while the catalog is read; a bare name finds its node when only one node has it. */
	const n = $derived.by(() => {
		if (!catalog.data) return undefined;
		const exact = nodes.find((c) => c.key === name);
		if (exact) return exact;
		const named = nodes.filter((c) => shortName(c.key) === name);
		return named.length === 1 ? named[0] : null;
	});
	$effect(() => {
		if (n && n.key !== name) goto(to(`/catalog/${encodeURIComponent(n.key)}${page.url.search}`), { replaceState: true });
	});
	const nodeHref = (key: string) => to(`/catalog/${encodeURIComponent(key)}`);
	const downstream = $derived(n ? nodes.filter((c) => c.upstream.includes(n.key)).map((c) => c.key) : []);
	const columns = $derived<NodeColumn[]>((n?.columns ?? []).map((c) => ({ name: c.name, type: c.type ?? null, nullable: c.nullable ?? null, description: c.description ?? '', audits: null })));
	const onNode = $derived(n && checks.data ? nodeChecks(checks.data, n.key) : []);
	const sets = $derived(n ? (discovered.data?.sets ?? []).filter((s) => s.nodes.some((d) => d.key === n.key) || s.assets.some((a) => (a.includes(':') ? a : `asset:${a}`) === n.key)) : []);
	const finished = $derived((runs.data ?? []).filter((r) => r.finished));
	const recentOutcomes = $derived(finished.slice(0, 20).map((r) => r.finished!).reverse());
	const failure = createResource((scope) => (n?.status === 'failed' && n.runId ? readNodeError(scope, n.runId, n.key) : Promise.resolve(null)), ['runs']);
	/** A declaration names an upstream node by its bare name, which is an asset's unless it gives a kind. */
	const keyOf = $derived.by(() => {
		const keys = new Map<string, string>();
		for (const c of nodes) if (!keys.has(shortName(c.key)) || c.kind === 'asset') keys.set(shortName(c.key), c.key);
		return (node: string) => (node.includes(':') ? node : (keys.get(node) ?? `asset:${node}`));
	});
	/** The catalog is read again on every run; an unchanged lineage keeps its object, so the picked column stays picked. */
	let shownLineage: { text: string; lineage: ColumnLineageData | null } | null = null;
	const colLineage = $derived.by(() => {
		const lineage = declaredLineage();
		const text = JSON.stringify(lineage);
		if (shownLineage?.text !== text) shownLineage = { text, lineage };
		return shownLineage.lineage;
	});
	const declaredLineage = () =>
		n
			? declaredColumnLineage(
					nodes.map((c) => ({
						key: c.key,
						kind: c.kind,
						status: c.status,
						columns: c.columns.map((col) => ({ name: col.name, type: col.type ?? null })),
						lineage: Object.fromEntries(Object.entries(c.columnLineage).map(([col, refs]) => [col, refs.map((r) => ({ node: keyOf(r.node), column: r.column }))]))
					})),
					n.key
				)
			: null;
	const graph = $derived({
		nodes: nodes.map((c) => ({ id: c.key, name: c.key, data: cardData(c) })),
		edges: nodes.flatMap((c) => c.upstream.map((up) => [up, c.key] as [string, string]))
	});

	const tabs = $derived.by(() => {
		const t: { value: Tab; label: string }[] = [{ value: 'overview', label: 'Overview' }];
		if (!n) return t;
		if (columns.length) t.push({ value: 'columns', label: 'Columns' });
		if (n.path) t.push({ value: 'code', label: 'Code' });
		t.push({ value: 'lineage', label: 'Lineage' });
		if (colLineage?.edges.length) t.push({ value: 'collineage', label: 'Column lineage' });
		t.push({ value: 'runs', label: 'Runs' });
		if (n.kind !== 'check') t.push({ value: 'checks', label: `Checks${onNode.length ? ` ${onNode.length}` : ''}` });
		return t;
	});
	// The URL keeps the tab, so back, forward and reloads restore it.
	const requested = $derived((page.url.searchParams.get('tab') ?? 'overview') as Tab);
	const tab = $derived<Tab>(tabs.some((t) => t.value === requested) ? requested : 'overview');
	function setTab(t: Tab) {
		const url = new URL(page.url);
		if (t === 'overview') url.searchParams.delete('tab');
		else url.searchParams.set('tab', t);
		goto(url, { replaceState: true, noScroll: true, keepFocus: true });
	}

	const refusal = $derived(place.can('job.run') ? null : 'Requires job.run');
	const execute = (selection: string[]) => goto(to(planHref({ select: selection.map(VOCABULARY.selectorOf).join(' '), exclude: '' })));
	const crumbs = $derived([
		{ label: 'Catalog', href: to('/catalog') },
		...(n ? [{ label: KIND_TABS.label(n.kind), href: to(`/catalog?kind=${n.kind}`) }] : [])
	]);
	const meta = $derived(n ? [n.statusAt ? `Last built ${formatAgo(n.statusAt, now.value)}` : 'Never built'] : []);
	const latest = $derived(finished[0] ?? null);
	function refresh() {
		catalog.refresh();
		checks.refresh();
		runs.refresh();
	}
</script>

<Topbar title="Catalog" subject="{name} · Catalog">
	<Button variant="ghost" size="icon-bar" onclick={refresh} title="Read the node again" aria-label="Refresh"><RefreshCwIcon /></Button>
	{#if n && n.kind !== 'check'}
		<span title={refusal ?? 'Open the plan for building this node'}>
			<Button size="bar" variant="default" disabled={refusal !== null} onclick={() => execute([n.key])}><PlayIcon class="size-3.5 fill-current stroke-none" />Build</Button>
		</span>
	{/if}
</Topbar>

<NodeView
	{name}
	node={n}
	error={catalog.error}
	vocabulary={VOCABULARY}
	{crumbs}
	{meta}
	lineageHref={to(`/lineage?focus=${encodeURIComponent(n?.key ?? name)}`)}
	{tabs}
	{tab}
	onselect={setTab}
	fill={tab === 'lineage' || tab === 'collineage'}
>
	{#snippet missing()}There's no node <code>{name}</code> in {place.current?.name}'s current snapshot.{/snippet}
	{#snippet body(t)}
		{#if n}
			{#if t === 'overview'}
				<NodeOverview node={n} {downstream} {columns} checks={onNode} {nodeHref} onTab={setTab} jobs={jobs.data?.filter((j) => j.nodes.includes(n.key)) ?? null} jobHref={(key) => to(`/jobs/${key}`)}>
					{#snippet panel()}
						<NodeStatusPanel node={n} {recentOutcomes}>
							{#snippet lastBuilt()}
								{#if n.runId}Last built in run <a class="link" href={to(`/runs/${n.runId}`)}>{n.runId.slice(0, 8)}</a> <span title={formatStamp(n.statusAt ?? undefined)}>{formatAgo(n.statusAt ?? undefined, now.value)}</span>{:else}Never built{/if}
							{/snippet}
							{#snippet stats()}
								<div><span>Rows</span><b>{latest?.rows == null ? '—' : latest.rows.toLocaleString('en-US')}</b></div>
								<div><span>Duration</span><b>{formatMs(latest?.durationMs)}</b></div>
								<div><span>Checks</span><b>{onNode.length ? `${onNode.filter((c) => c.outcome === 'pass').length}/${onNode.length}` : '—'}</b></div>
								{#if finished.length}<div><span>Builds · {finished.length}</span><b>{finished.filter((r) => r.finished === 'failed').length} failed</b></div>{/if}
							{/snippet}
						</NodeStatusPanel>
					{/snippet}
					{#snippet sections()}
						{#if failure.data}
							<section class="error" data-testid="node-error">
								<b>{failure.data.code ?? 'Failed'}</b>{#if failure.data.path} · <code>{failure.data.path}</code>{/if}
								{#if failure.data.message}<pre>{failure.data.message}</pre>{/if}
							</section>
						{/if}
						{#if code.data}
							<section class="section"><CodePreview file={codeFile(code.data)} code={code.data.source} firstLine={code.data.line} maxLines={16} onOpen={() => setTab('code')} /></section>
						{/if}
						{#each sets as set (set.name)}
							<section class="facts" data-testid="discovered-set"><h3>Discovered set</h3><DiscoveredFacts {set} now={now.value} /></section>
						{/each}
					{/snippet}
				</NodeOverview>
			{:else if t === 'columns'}
				<NodeColumns {columns} />
			{:else if t === 'code'}
				<div class="p-5">
					{#if code.data}
						<CodePreview file={codeFile(code.data)} code={code.data.source} firstLine={code.data.line} maxLines={code.data.end_line - code.data.line + 1} />
					{:else if code.data === null}
						<p class="muted">This snapshot published no source for <code>{n.path}</code>; publish again to show it.</p>
					{/if}
				</div>
			{:else if t === 'lineage'}
				{#if graph.nodes.length}
					<GraphBoundary><ScopedLineage focal={n.key} graphNodes={graph.nodes} graphEdges={graph.edges} onExecute={execute} executeRefusal={refusal} /></GraphBoundary>
				{/if}
			{:else if t === 'collineage' && colLineage}
				<GraphBoundary><ColumnLineage declared focal={n.key} models={colLineage.models} colEdges={colLineage.edges} /></GraphBoundary>
			{:else if t === 'runs'}
				<NodeRuns runs={runs.data ?? []} now={now.value} jobHref={(key) => to(`/jobs/${encodeURIComponent(key)}`)} />
			{:else if t === 'checks'}
				<NodeChecks checks={onNode} now={now.value} {openRow} />
			{/if}
		{/if}
	{/snippet}
</NodeView>

<style>
	.link {
		color: var(--primary);
	}
	.muted {
		color: var(--muted-foreground);
	}
	.error {
		margin-top: 16px;
		padding: 10px 12px;
		border: 1px solid var(--sb-error);
		border-radius: var(--radius);
		font-size: 12.5px;
	}
	.error pre {
		margin: 8px 0 0;
		white-space: pre-wrap;
		font-size: 12px;
	}
	.section {
		margin-top: 24px;
	}
	.facts {
		margin-top: 24px;
		font-size: 12.5px;
	}
	.facts h3 {
		margin: 0 0 8px;
		font-size: 13px;
		font-weight: 600;
	}
	code {
		font: 12px var(--font-mono);
	}
</style>
