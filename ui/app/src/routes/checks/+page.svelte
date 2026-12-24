<script lang="ts">
	import CheckList from '@sqlstack/dagnet-ui/check-list.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import { PRODUCT, openRow, to } from '$lib/app';
	import { listChecks, type AssetCheck } from '$lib/checks';
	import { createResource } from '$lib/resource.svelte';
	import { useNow } from '$lib/now.svelte';

	const checks = createResource(listChecks, ['checks', 'runs', 'snapshot']);
	const now = useNow();
	let search = $state('');
	const filtered = $derived(
		(checks.data ?? []).filter((c) => !search || c.name.includes(search) || c.checks.some((name) => name.includes(search)))
	);
	const columns: TableColumn[] = [{ id: 'checks', label: 'Assets', width: '30%' }];
</script>

<Topbar product={PRODUCT} title="Checks" />
<div class="flex min-h-0 flex-1 flex-col">
	<div class="bar">
		<input class="search" type="search" placeholder="Search checks and assets" bind:value={search} />
	</div>
	<CheckList {checks} {filtered} now={now.value} opensCheck={() => true} {openRow} {to} detailColumns={columns} results={false}>
		{#snippet details(c: AssetCheck)}
			<td><span class="assets">{#each c.checks as name (name)}<code>{name}</code>{/each}</span></td>
		{/snippet}
	</CheckList>
</div>

<style>
	.bar {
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
	.assets {
		display: inline-flex;
		gap: 6px;
		font-size: 12px;
	}
</style>
