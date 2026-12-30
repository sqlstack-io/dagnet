<script lang="ts">
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import { formatStamp } from '@sqlstack/ui-kit/time';
	import { publicationGroups } from '$lib/health';
	import { createResource } from '$lib/resource.svelte';
	import Versions from './versions.svelte';

	let { location }: {
		location: { location_id: string; target: string; name: string };
	} = $props();

	const scope = $derived({ locationId: location.location_id, target: location.target });
	const history = createResource(publicationGroups, ['snapshot'], { scope: () => scope });

	// Set the initial disclosure once. Live refreshes must leave the user's choice alone.
	function openDefault(element: HTMLDetailsElement, name: string) {
		element.open = name === 'default';
	}
</script>

<section>
	<h3>Publications<span>{location.name} · {location.target}</span></h3>
	{#if history.error}
		<p role="alert">{history.error}</p>
	{:else if !history.data}
		<p>Loading publications…</p>
	{:else if !history.data.length}
		<p>No publications yet.</p>
	{:else}
		{#each history.data as group (group.name)}
			{@const newest = group.recent[0]}
			<details use:openDefault={group.name}>
				<summary>
					<div>
						<strong>{group.name}</strong>
						{#if group.name !== 'default'}<span class="named">Named</span>{/if}
						{#if !newest.serving}v{newest.generation}{/if}
						{#if group.serving_generation != null}<StatusLabel tone="var(--sb-success)" label="Serving v{group.serving_generation}" />{/if}
						<span>{group.retained} {group.retained === 1 ? 'version' : 'versions'}</span>
						<span>Last published <time datetime={newest.published_at}>{formatStamp(newest.published_at)}</time></span>
					</div>
				</summary>
				{#key JSON.stringify(group)}<Versions {group} {scope} />{/key}
			</details>
		{/each}
	{/if}
</section>

<style>
	section { grid-column: 1 / -1; min-width: 0; font-size: 13px; overflow-wrap: anywhere; }
	h3, details { border-top: 1px solid var(--border); }
	h3, p { padding: 16px 20px; }
	h3, div { display: flex; flex-wrap: wrap; align-items: center; gap: 5px 12px; }
	h3, strong { font-weight: 600; }
	span, p { color: var(--muted-foreground); font-size: 12px; font-weight: 400; }
	p[role='alert'] { color: var(--sb-error); }
	summary { cursor: pointer; padding: 12px 20px; }
	summary:hover, details[open] summary { background: var(--sb-hover); }
	summary div { display: inline-flex; vertical-align: top; width: calc(100% - 22px); margin-left: 5px; }
	.named { font-size: 11px; padding: 0 5px; border: 1px solid var(--border); border-radius: var(--radius); }
	@media (min-width: 900px) { div > span:last-child { margin-left: auto; } }
</style>
