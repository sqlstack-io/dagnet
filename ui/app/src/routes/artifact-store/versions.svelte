<script lang="ts">
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import { formatBytes } from '@sqlstack/ui-kit/counts';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import { formatStamp } from '@sqlstack/ui-kit/time';
	import { olderPublications, type publicationGroups } from '$lib/health';

	let { group, scope }: {
		group: Awaited<ReturnType<typeof publicationGroups>>[number];
		scope: { locationId: string; target: string };
	} = $props();
	let older = $state<typeof group.recent>([]);
	let loading = $state(false);
	let error = $state('');
	const rows = $derived([...group.recent, ...older]);
	const remaining = $derived(group.retained - rows.length);
	const sizes = $derived(rows.some((s) => s.upload_bytes != null));
	const publishers = $derived(rows.some((s) => s.published_by));

	async function more() {
		loading = true;
		error = '';
		try {
			const before = rows.at(-1)?.target_generation;
			const page = before == null ? [] : await olderPublications(scope, group.name, before);
			if (!page.length) error = 'Publication history changed. Reload to see retained versions.';
			older.push(...page);
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		} finally {
			loading = false;
		}
	}
</script>

<table aria-label="Versions of {group.name}">
	<thead><tr><th>Version</th><th>Published</th>{#if publishers}<th>Published by</th>{/if}{#if sizes}<th class="size">Upload size</th>{/if}</tr></thead>
	<tbody>
		{#each rows as row (row.snapshot_id)}
			<tr>
				<td><div>v{row.generation}{#if row.serving}<StatusLabel tone="var(--sb-success)" label="Serving" />{/if}</div></td>
				<td><time datetime={row.published_at}>{formatStamp(row.published_at)}</time></td>
				{#if publishers}<td>{row.published_by ?? '—'}</td>{/if}
				{#if sizes}<td class="size">{formatBytes(row.upload_bytes)}</td>{/if}
			</tr>
		{/each}
	</tbody>
</table>
{#if remaining > 0}
	<footer>
		<Button size="sm" variant="outline" disabled={loading} onclick={more}>{loading ? 'Loading…' : `Show ${Math.min(remaining, 100)} older`}</Button>
		{#if remaining > 100}<span>{remaining} older versions remaining</span>{/if}
		{#if error}<span role="alert">{error}</span>{/if}
	</footer>
{/if}

<style>
	table { width: 100%; font-variant-numeric: tabular-nums; text-align: left; }
	th, td { padding: 8px 20px; }
	th { overflow-wrap: normal; }
	th, footer { color: var(--muted-foreground); font-weight: 500; font-size: 12px; }
	td, footer { border-top: 1px solid var(--border); }
	.size { text-align: right; }
	div, footer { display: flex; align-items: center; gap: 6px 12px; flex-wrap: wrap; }
	footer { padding: 10px 20px; }
	[role='alert'] { color: var(--sb-error); }
	@media (max-width: 650px) {
		th, td { padding: 6px 5px; font-size: 12px; }
		th:first-child, td:first-child { padding-left: 12px; }
		th:last-child, td:last-child { padding-right: 12px; }
	}
</style>
