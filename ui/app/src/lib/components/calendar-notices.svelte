<script lang="ts">
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import CalendarIcon from '@lucide/svelte/icons/calendar-days';
	import { calendarNotice } from '@sqlstack/dagnet-ui/problems';
	import { getCalendars } from '$lib/health';
	import { place } from '$lib/place.svelte';

	let { now, server = false, trigger }: { now: number; server?: boolean; trigger?: string } = $props();
	const calendars = getCalendars();
	const shown = $derived(calendars()
		.filter(c => server || (!place.snapshot && c.location_id === place.scope?.locationId && c.target === place.scope.target && (!trigger || trigger === c.trigger_id)))
		.map(c => ({ ...c, ...calendarNotice(c, now) }))
		.sort((a, b) => Number(b.warning) - Number(a.warning)));
</script>

{#if shown.length}
	<section aria-label="Calendar status" role="status">
		{#each shown as c (c.trigger_id)}
			<div class="notice" class:warning={c.warning}>
				{#if c.warning}<TriangleAlertIcon size={16} aria-hidden="true" />{:else}<CalendarIcon size={16} aria-hidden="true" />{/if}
				<div>
					<p><strong>{c.name}</strong>{server ? ` · ${c.location_name} · ${c.target}` : ''}: {c.title}</p>
					<p class="remedy">{c.detail}</p>
				</div>
			</div>
		{/each}
	</section>
{/if}

<style>
	section {
		max-height: 30vh;
		overflow: auto;
	}
	.notice {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr);
		gap: 8px;
		padding: 12px 20px;
		border-bottom: 1px solid var(--border);
		font-size: 13px;
		overflow-wrap: anywhere;
	}
	.warning { background: color-mix(in srgb, var(--sb-warning) 7%, var(--background)); }
	.notice :global(svg) { margin-top: 2px; }
	.warning :global(svg) { color: var(--sb-warning); }
	.remedy { color: var(--muted-foreground); margin-top: 2px; }
</style>
