<script lang="ts">
	import LocationDetail from '@sqlstack/dagnet-ui/location-detail.svelte';
	import type { Problem } from '@sqlstack/dagnet-ui/problems';
	import Topbar from '$lib/components/app-topbar.svelte';
	import ProblemRows from '$lib/components/problem-rows.svelte';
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
</script>

<Topbar title="Locations" subject={shown ? `${shown.name} · Locations` : null} />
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
	{#snippet problemList(rows: Problem[], empty: string)}<ProblemRows {rows} {empty} now={now.value} />{/snippet}
</LocationDetail>
