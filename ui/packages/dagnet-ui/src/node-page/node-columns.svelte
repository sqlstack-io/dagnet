<script lang="ts">
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import type { NodeColumn } from './types';

	// A node's columns. Nullable and Audits show only when the product reports them for some column.
	let { columns }: { columns: NodeColumn[] } = $props();
	const nullable = $derived(columns.some((c) => c.nullable !== null));
	const audits = $derived(columns.some((c) => c.audits !== null));
	const tableColumns = $derived<TableColumn[]>([
		{ id: 'column', label: 'Column', minWidth: 180 },
		{ id: 'type', label: 'Type', width: '160px' },
		...(nullable ? [{ id: 'nullable', label: 'Nullable', width: '90px' }] : []),
		{ id: 'description', label: 'Description', width: '40%' },
		...(audits ? [{ id: 'audits', label: 'Audits', width: '22%', truncate: false }] : [])
	]);
</script>

<DataTable class="static" embedded columns={tableColumns} rows={columns} key={(c) => c.name} empty="No columns declared.">
	{#snippet row(c)}
		<tr>
			<td><code>{c.name}</code></td>
			<td><code class="muted">{c.type ?? '—'}</code></td>
			{#if nullable}<td class="muted">{c.nullable === null ? '—' : c.nullable ? 'Yes' : 'No'}</td>{/if}
			<td class="muted">{c.description}</td>
			{#if audits}
				<td><div class="tags">{#each c.audits ?? [] as a (a)}<span class="sb-tag">{a}</span>{:else}<span class="muted">—</span>{/each}</div></td>
			{/if}
		</tr>
	{/snippet}
</DataTable>

<style>
	.muted {
		color: var(--muted-foreground);
	}
	.tags {
		display: flex;
		flex-wrap: wrap;
		gap: 4px;
	}
	code {
		font: 12px var(--font-mono);
	}
</style>
