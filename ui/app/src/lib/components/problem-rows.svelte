<script lang="ts">
	// Open problems as the location page and the server strip list them: how serious, what, and since when.
	import type { Problem } from '@sqlstack/dagnet-ui/problems';
	import RelativeTime from '@sqlstack/ui-kit/list/relative-time.svelte';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';

	let { rows, empty, now }: { rows: readonly Problem[]; empty: string; now: number } = $props();
	const tone = (p: Problem) => (p.severity === 'critical' ? 'var(--sb-error)' : 'var(--sb-warning)');
</script>

<ul class="problems" data-testid="problems">
	{#each rows as p (p.id)}
		<li>
			<StatusLabel tone={tone(p)} label={p.stopsRuns ? 'Stops runs' : p.severity === 'critical' ? 'Critical' : 'Needs attention'} />
			<span class="message">{p.message}</span>
			<span class="muted"><RelativeTime value={formatAgo(p.occurredAt, now)} exact={formatStamp(p.occurredAt)} /></span>
		</li>
	{:else}
		<li class="muted">{empty}</li>
	{/each}
</ul>

<style>
	.problems {
		display: grid;
		gap: 10px;
		font-size: 13px;
	}
	.problems li {
		display: flex;
		gap: 10px;
		align-items: baseline;
	}
	.message {
		flex: 1;
	}
	.muted {
		color: var(--muted-foreground);
	}
</style>
