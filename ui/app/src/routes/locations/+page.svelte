<script lang="ts">
	import LocationList from '@sqlstack/dagnet-ui/location-list.svelte';
	import Topbar from '$lib/components/app-topbar.svelte';
	import { openRow, PRODUCT, to } from '$lib/app';
	import ServerStatus from '@sqlstack/dagnet-ui/server-status.svelte';
	import ProblemRows from '$lib/components/problem-rows.svelte';
	import { listLocations, listServerProblems, readPlatformHealth, verdictWords, type LocationSummary } from '$lib/health';
	import { useNow } from '$lib/now.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';

	/** A location that goes quiet sends no change, so the list reads again well inside the 90 s it takes to count as quiet. */
	const STALE_CHECK_MS = 30_000;
	const now = useNow();
	const locations = createResource(() => listLocations(place.choices, Date.now()), ['location_health', 'snapshot', 'ticks'], { everyMs: STALE_CHECK_MS });
	// The scheduler and servers are liveness signals with no change of their own; read them again while the page is open, as SQLBuild does.
	const health = createResource(readPlatformHealth, ['location_health', 'ticks'], { serverWide: true, everyMs: 15_000 });
	const serverProblems = createResource(() => listServerProblems(Date.now()), ['location_health', 'ticks'], { serverWide: true, everyMs: 15_000 });
	function verdictOf(l: LocationSummary) {
		const { color, label } = verdictWords(l.verdict);
		return { ok: l.verdict.fact === 'healthy', color, label };
	}
</script>

<Topbar title="Locations" />
<ServerStatus {health} now={now.value} openServerProblems={serverProblems.data?.length ?? 0}>
	<ProblemRows rows={serverProblems.data ?? []} empty="No open server problems." now={now.value} />
</ServerStatus>
<LocationList {locations} now={now.value} opensDetail {to} {openRow} {verdictOf} extraColumn={{ id: 'target', label: 'Target', width: '160px' }}>
	{#snippet target(l)}
		<div class="cell-desc">{l.version ? `dgn ${l.version}` : 'not published'}</div>
	{/snippet}
	{#snippet extra(l)}
		<code>{l.target}</code>
	{/snippet}
</LocationList>
