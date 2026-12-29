<script lang="ts">
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import { calendarWarning } from '@sqlstack/dagnet-ui/problems';
	import { getLowCalendars } from '$lib/health';
	import { place } from '$lib/place.svelte';

	let { now, server = false, trigger }: { now: number; server?: boolean; trigger?: string } = $props();
	const calendars = getLowCalendars();
	const shown = $derived(calendars().filter(c => server || (!place.snapshot && c.location_id === place.scope?.locationId && c.target === place.scope.target && (!trigger || trigger === c.trigger_id))));
</script>

{#if shown.length}
	<section aria-label="Calendar warnings" role="status">
		<TriangleAlertIcon size={16} aria-hidden="true" />
		<div>
			{#each shown as c (c.trigger_id)}
				<p><strong>{c.name}</strong>{server ? ` · ${c.location_name} · ${c.target}` : ''}: {calendarWarning(c, now)}</p>
			{/each}
			<p class="remedy">Check the calendar and publish the default snapshot with future times.</p>
		</div>
	</section>
{/if}

<style>
	section {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr);
		gap: 8px;
		max-height: 30vh;
		overflow: auto;
		padding: 12px 20px;
		border-bottom: 1px solid var(--border);
		background: color-mix(in srgb, var(--sb-warning) 7%, var(--background));
		font-size: 13px;
		overflow-wrap: anywhere;
	}
	section :global(svg) { color: var(--sb-warning); margin-top: 2px; }
	.remedy { color: var(--muted-foreground); margin-top: 2px; }
</style>
