<script lang="ts">
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import RelativeTime from '@sqlstack/ui-kit/list/relative-time.svelte';
	import SegmentedFilter from '@sqlstack/ui-kit/list/segmented-filter.svelte';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';
	import { PRODUCT, openRow, to } from '$lib/app';
	import { listNodes, outcomeLabel, outcomeTone } from '$lib/nodes';
	import { useNow } from '$lib/now.svelte';
	import { createResource } from '$lib/resource.svelte';

	const nodes = createResource(listNodes, ['runs', 'snapshot']);
	const now = useNow();
	let search = $state('');
	let view = $state<'all' | 'failed'>('all');
	const all = $derived(nodes.data ?? []);
	const failed = $derived(all.filter((n) => n.outcome === 'failed').length);
	const filtered = $derived(
		all.filter((n) => (view === 'all' || n.outcome === 'failed') && (!search || n.key.includes(search) || n.tags.some((t) => t.includes(search))))
	);
	const columns: TableColumn[] = [
		{ id: 'name', label: 'Node', minWidth: 200 },
		{ id: 'kind', label: 'Kind', width: '90px' },
		{ id: 'outcome', label: 'Newest outcome', width: '150px' },
		{ id: 'tags', label: 'Tags', width: '24%' },
		{ id: 'upstream', label: 'Reads', width: '80px' },
		{ id: 'ended', label: 'Built', width: '130px' }
	];
	const href = (key: string) => `/catalog/${encodeURIComponent(key)}`;
</script>

<Topbar product={PRODUCT} title="Catalog" />
<div class="flex min-h-0 flex-1 flex-col">
	<div class="bar">
		<input class="search" type="search" placeholder="Search nodes and tags" bind:value={search} />
		<SegmentedFilter
			bind:value={view}
			options={[
				{ value: 'all', label: 'All', count: all.length },
				{ value: 'failed', label: 'Failed', count: failed }
			]}
		/>
	</div>
	<DataTable {columns} rows={filtered} key={(n) => n.key} rowHeight={40} resource={nodes} empty={all.length ? 'No nodes match the filter.' : 'The current snapshot has no nodes.'}>
		{#snippet row(n)}
			<tr onclick={(e) => openRow(e, href(n.key))}>
				<td><a class="node" href={to(href(n.key))} title={n.key}>{n.name}</a></td>
				<td class="muted">{n.kind}</td>
				<td><StatusLabel tone={outcomeTone[n.outcome]} label={outcomeLabel[n.outcome]} muted={n.outcome === 'never'} /></td>
				<td><span class="tags">{#each n.tags as t (t)}<code>{t}</code>{/each}</span></td>
				<td class="num muted">{n.dependsOn.length}</td>
				<td><RelativeTime value={formatAgo(n.endedAt ?? undefined, now.value)} exact={formatStamp(n.endedAt ?? undefined)} /></td>
			</tr>
		{/snippet}
	</DataTable>
</div>

<style>
	.bar {
		display: flex;
		gap: 12px;
		align-items: center;
		padding: 12px 24px;
		border-bottom: 1px solid var(--border);
	}
	.search {
		width: 280px;
		padding: 5px 10px;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		background: transparent;
		font-size: 12.5px;
	}
	.node {
		color: var(--foreground);
		font: 12px var(--font-mono);
	}
	.tags {
		display: inline-flex;
		gap: 6px;
		font-size: 12px;
	}
	.muted {
		color: var(--muted-foreground);
	}
</style>
