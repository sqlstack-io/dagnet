<script lang="ts">
	import LocationDetail from '@sqlstack/dagnet-ui/location-detail.svelte';
	import type { Problem } from '@sqlstack/dagnet-ui/problems';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import RelativeTime from '@sqlstack/ui-kit/list/relative-time.svelte';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';
	import { page } from '$app/state';
	import { PRODUCT, to } from '$lib/app';
	import { listProblems, readTargetHealth, verdictWords, type TargetHealth } from '$lib/health';
	import { useNow } from '$lib/now.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { locationKey } from '$lib/settings';

	const TOPICS = ['location_health', 'snapshot', 'ticks', 'runs'];
	/** A location that goes quiet sends no change, so these read again well inside the 90 s it takes to count as quiet. */
	const STALE_CHECK_MS = 30_000;
	const now = useNow();
	/** The location the address names, among those the person may view; `dgn server` serves one target per location. */
	const shown = $derived(place.choices.find((c) => c.location_id === page.params.id) ?? null);
	const scope = () => (shown ? { locationId: shown.location_id, target: shown.target } : null);
	const location = createResource((s) => readTargetHealth(s, shown?.name ?? s.locationId, Date.now()), TOPICS, { everyMs: STALE_CHECK_MS, scope });
	const problems = createResource((s) => listProblems(s, Date.now()), TOPICS, { everyMs: STALE_CHECK_MS, scope });
	const tone = (p: Problem) => (p.severity === 'critical' ? 'var(--sb-error)' : 'var(--sb-warning)');
</script>

<Topbar product={PRODUCT} title="Locations" subject={shown ? `${shown.name} · Locations` : null} />
<LocationDetail
	id={shown ? locationKey({ locationId: shown.location_id, target: shown.target }) : ''}
	{location}
	{problems}
	history={false}
	notRunning="sensors aren't being checked"
	now={now.value}
	{to}
	verdictOf={(l: TargetHealth) => verdictWords(l.verdict)}
	targetLabel={(l: TargetHealth) => `target ${l.target}`}
	targetDetail={(l: TargetHealth) => l.target}
	deployedWith={(l: TargetHealth) => (l.version ? `dgn ${l.version}` : 'dgn publish')}
	reloadHelp="The location agent's log has the error."
	problemsHelp="What the server sees wrong now: a stopped scheduler, a location that went quiet, late schedules and triggers that need attention. Each clears once its cause does."
>
	{#snippet actions()}{/snippet}
	{#snippet problemList(rows: Problem[], empty: string)}
		<ul class="problems" data-testid="problems">
			{#each rows as p (p.id)}
				<li>
					<StatusLabel tone={tone(p)} label={p.stopsRuns ? 'Stops runs' : p.severity === 'critical' ? 'Critical' : 'Needs attention'} />
					<span class="message">{p.message}</span>
					<span class="muted"><RelativeTime value={formatAgo(p.occurredAt, now.value)} exact={formatStamp(p.occurredAt)} /></span>
				</li>
			{:else}
				<li class="muted">{empty}</li>
			{/each}
		</ul>
	{/snippet}
</LocationDetail>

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
