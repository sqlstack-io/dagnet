<script lang="ts">
	import { formatBytes } from '@sqlstack/ui-kit/counts';
	import type { Resource } from '@sqlstack/ui-kit/list/resource';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import { formatStamp } from '@sqlstack/ui-kit/time';
	import { readPublications } from '$lib/health';
	import { createResource } from '$lib/resource.svelte';

	let { location, current }: {
		location: { location_id: string; target: string; name: string };
		current?: Resource<Awaited<ReturnType<typeof readPublications>>>;
	} = $props();

	// The top bar already reads the active location. Other targets load on expansion.
	const other = createResource(readPublications, ['snapshot'], {
		scope: () => current ? null : { locationId: location.location_id, target: location.target }
	});
	const history = $derived(current ?? other);
	const rows = $derived(history.data?.snapshots ?? []);
	const sizes = $derived(rows.some((s) => s.upload_bytes != null));
	const names = $derived(rows.some((s) => s.snapshot_name));
	const publishers = $derived(rows.some((s) => s.published_by));
</script>

<section>
	<h3>Recent publications{history.data && !history.error ? ` (${rows.length})` : ''}<span>{location.name} · {location.target}</span></h3>
	{#if history.error}
		<p role="alert">{history.error}</p>
	{:else if !history.data}
		<p>Loading publications…</p>
	{:else if !rows.length}
		<p>No publications yet.</p>
	{:else}
		<table aria-label="Recent publications for {location.name} · {location.target}">
			<thead><tr><th>Version</th>{#if names}<th>Snapshot</th>{/if}<th>Published</th>{#if publishers}<th>Published by</th>{/if}{#if sizes}<th class="size">Upload size</th>{/if}</tr></thead>
			<tbody>
				{#each rows as row (row.snapshot_id)}
					<tr>
						<td><div>v{row.generation}{#if row.serving}<StatusLabel tone="var(--sb-success)" label="Serving" />{/if}</div></td>
						{#if names}<td>{row.snapshot_name ?? '—'}</td>{/if}
						<td><time datetime={row.published_at}>{formatStamp(row.published_at)}</time></td>
						{#if publishers}<td>{row.published_by ?? '—'}</td>{/if}
						{#if sizes}<td class="size">{formatBytes(row.upload_bytes)}</td>{/if}
					</tr>
				{/each}
			</tbody>
		</table>
	{/if}
</section>

<style>
	section { grid-column: 1 / -1; min-width: 0; overflow-x: auto; font-size: 13px; }
	h3, td { border-top: 1px solid var(--border); }
	h3, p { padding: 16px 20px; }
	h3, div { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; }
	h3 { font-weight: 600; }
	span, th, p { color: var(--muted-foreground); font-size: 12px; font-weight: 400; }
	p[role='alert'] { color: var(--sb-error); }
	table { width: 100%; font-variant-numeric: tabular-nums; text-align: left; }
	th, td { padding: 9px 20px; overflow-wrap: anywhere; }
	th { background: var(--sb-hover); font-weight: 500; white-space: nowrap; }
	.size { text-align: right; white-space: nowrap; }
	time, div { white-space: nowrap; }
</style>
