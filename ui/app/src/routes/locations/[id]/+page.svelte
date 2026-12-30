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
	import { listNames } from '$lib/snapshots';
	import { goto } from '$app/navigation';
	import Panel from '@sqlstack/ui-kit/panel.svelte';
	import PanelNote from '@sqlstack/ui-kit/panel-note.svelte';
	import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';

	const TOPICS = ['location_health', 'snapshot', 'ticks', 'runs'];
	/** A location that goes quiet sends no change, so these read again well inside the 90 s it takes to count as quiet. */
	const STALE_CHECK_MS = 30_000;
	const now = useNow();
	/** The location the address names, among those the person may view; `dgn server` serves one target per location. */
	const shown = $derived(place.choices.find((c) => c.location_id === page.params.id) ?? null);
	const scope = () => (shown ? { locationId: shown.location_id, target: shown.target } : null);
	const location = createResource((s) => readTargetHealth(s, shown?.name ?? s.locationId, Date.now()), TOPICS, { everyMs: STALE_CHECK_MS, scope });
	const problems = createResource((s) => listProblems(s, Date.now()), TOPICS, { everyMs: STALE_CHECK_MS, scope });
	const names = createResource(listNames, ['snapshot'], { everyMs: STALE_CHECK_MS, scope });

	// A shared row link selects only a compiled snapshot on this authorized target.
	$effect(() => {
		const name = page.url.searchParams.get('snapshot');
		if (!name || !shown || !names.data) return;
		const row = names.data.snapshots.find(s => s.name === name && s.generation != null);
		if (!row || !names.data.allow_named_snapshots) return;
		place.choose(shown.location_id, row.name === 'default' ? null : row);
		void goto(to('/jobs'), { replaceState: true });
	});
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
	reloadHelp="The location worker's log has the error."
	problemsHelp="What the server sees wrong now: a stopped scheduler, a location that went quiet, late schedules and triggers that need attention. Each clears once its cause does."
>
	{#snippet actions()}{/snippet}
	{#snippet snapshots()}
		<Panel title="Snapshots">
			{#if names.error}
				<PanelNote error>Couldn't load snapshots: {names.error}</PanelNote>
			{:else if names.data && !names.data.allow_named_snapshots}
				<PanelNote>Named snapshots are off for {shown?.target}.</PanelNote>
			{:else if names.data && !names.data.snapshots.length}
				<PanelNote>Nothing published yet.</PanelNote>
			{:else if names.data && shown}
				{@const locationId = shown.location_id}
				<div class="overflow-x-auto">
					<table class="w-full text-left text-[13px]">
						<thead class="text-muted-foreground"><tr><th>Snapshot</th><th>Version</th><th>Branch</th><th>Published by</th><th>Published</th><th>Environment</th><th>Last compile</th></tr></thead>
						<tbody>
							{#each names.data.snapshots as row (row.name)}
								<tr class="border-t" class:selectable={row.generation != null}>
									<td><code>{#if row.generation != null}<a href={to(`/locations/${locationId}?snapshot=${encodeURIComponent(row.name)}`)}>{row.name}</a>{:else}{row.name}{/if}</code></td>
									<td>{row.generation == null ? '—' : `v${row.generation}`}</td>
									<td><code class="branch">{row.branch ?? '—'}</code></td>
									<td>{row.published_by ?? '—'}</td>
									<td title={formatStamp(row.published_at)}>{formatAgo(row.published_at, now.value)}</td>
									<td><code title={row.environment_hash ?? undefined}>{row.environment_hash?.slice(0, 10) ?? '—'}</code></td>
									<td>
										{#if row.last_error}
											<details class="relative z-10">
												<summary class="cursor-pointer whitespace-nowrap text-[var(--sb-error)]">Didn't compile</summary>
												<pre class="max-h-48 w-72 overflow-auto whitespace-pre-wrap py-2 text-xs">{row.last_error}</pre>
											</details>
										{:else}Compiled{/if}
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			{:else}
				<PanelNote>Loading snapshots…</PanelNote>
			{/if}
		</Panel>
	{/snippet}
	{#snippet problemList(rows: Problem[], empty: string)}<ProblemRows {rows} {empty} now={now.value} />{/snippet}
</LocationDetail>

<style>
	th, td { padding: 8px 12px 8px 0; overflow-wrap: anywhere; }
	th { font-weight: 500; white-space: nowrap; }
	.branch { display: block; min-width: 10ch; }
	.selectable { position: relative; cursor: pointer; }
	.selectable a { cursor: pointer; color: var(--primary); text-decoration: underline; text-underline-offset: 3px; }
	.selectable:hover, .selectable:focus-within { background: var(--muted); }
	.selectable a::after { content: ''; position: absolute; inset: 0; }
</style>
