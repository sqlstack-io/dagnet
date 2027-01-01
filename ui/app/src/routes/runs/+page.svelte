<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import PlayIcon from '@lucide/svelte/icons/play';
	import Topbar from '$lib/components/app-topbar.svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import RunTimeline from '@sqlstack/dagnet-ui/run-timeline.svelte';
	import UnreadableRuns from '@sqlstack/dagnet-ui/unreadable-runs.svelte';
	import type { RunsHost } from '@sqlstack/dagnet-ui/runs-list/host';
	import { toRun, toRunPage } from '@sqlstack/dagnet-ui/run-wire';
	import RunList from '@sqlstack/dagnet-ui/runs-list/run-list.svelte';
	import RunsToolbar from '@sqlstack/dagnet-ui/runs-list/runs-toolbar.svelte';
	import { createRunsState } from '@sqlstack/dagnet-ui/runs-list/state.svelte';
	import { PRODUCT, to } from '$lib/app';
	import { live } from '$lib/live.svelte';
	import { useNow } from '$lib/now.svelte';
	import { person } from '$lib/person.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { runsClient, watchChanges } from '$lib/runs';
	import { readTimeline } from '$lib/timeline';
	import RunQueue from './run-queue.svelte';

	/** Controls inside a row that act on their own rather than open the run. */
	const ROW_CONTROL = 'a, button, input, label, [data-control]';

	const clock = useNow();
	const now = $derived(clock.value);

	const scope = $derived(place.scope);

	// What the list needs of this app; the getters keep it reading the live state.
	const host: RunsHost = {
		get url() {
			return page.url;
		},
		replaceUrl: (url) => void goto(url, { replaceState: true, noScroll: true, keepFocus: true }),
		open: (path) => void goto(to(path)),
		to,
		openRow(event, path) {
			if ((event.target as Element).closest(ROW_CONTROL)) return;
			if (event.metaKey || event.ctrlKey || event.button === 1) window.open(to(path), '_blank', 'noopener');
			else void goto(to(path));
		},
		get scope() {
			return scope;
		},
		get now() {
			return now;
		},
		get connection() {
			return scope ? live.of(`${scope.locationId}/${scope.target}`) : 'offline';
		},
		get userName() {
			return person.bootstrap?.access.name ?? null;
		},
		// A person cancels runs here and reruns them from their page; the server decides whether they may.
		can: (permission) => permission === 'run.cancel',
		supports: () => true,
		client: {
			listRunRows: (s, query) => runsClient.listRunRows({ ...s, target: scope?.target ?? '' }, query),
			cancelRun: (s, runId) => runsClient.cancelRun({ ...s, target: scope?.target ?? '' }, runId),
			cancelMatchingRuns: (s, query) => runsClient.cancelMatchingRuns({ ...s, target: scope?.target ?? '' }, query)
		},
		queryAware: true,
		onChange: (handler, view) => {
			const current = scope;
			if (!current) return () => {};
			return watchChanges(current, (channel, change) => {
				// The target-wide notice also covers attention. Only run:<id> changes a list row.
				if (channel === 'runs') return;
				const delta = change?.delta;
				handler(channel, delta && { order: delta.order, members: delta.members, ...toRunPage(delta, current.locationId, toRun) });
			}, JSON.stringify(view));
		},
		selectionHref: () => to('/runs'),
		cli: 'dgn',
		commandSelection: () => [],
		narrowingTag: (_, jobKey) => ({ text: 'partial', title: `Ran part of ${jobKey ?? 'the job'}` })
	};
	const list = createRunsState(host);
	const p = $derived(list.params);
	const queue = createResource((s) => runsClient.listQueue(s), ['runs'], { scope: () => p.view === 'queue' ? scope : null });
	let timelineQuery = $state('');
</script>

<Topbar title="Runs">
	<Button size="bar" variant="default" disabled={!place.can('job.run')} title={place.can('job.run') ? undefined : 'Requires job.run'} onclick={() => goto(to('/plan'))}><PlayIcon class="size-3.5 fill-current stroke-none" />New run</Button>
</Topbar>
<RunsToolbar {list} namedSnapshots queued={queue.data ? queue.data.length : queue.error ? null : list.counts?.queue} />
{#if p.view === 'timeline'}
	<div class="timeline-page"><RunTimeline read={readTimeline} {to} bind:query={timelineQuery} /></div>
{:else if p.view === 'queue'}
	<UnreadableRuns runs={list.unreadable} />
	<RunQueue entries={queue.data ?? []} resource={queue} {now} />
{:else}
	<UnreadableRuns runs={list.unreadable} />
	<RunList {list} noRuns="No runs yet. Scheduled and sensor jobs list their runs here once they start." />
{/if}

<style>
	.timeline-page {
		display: flex;
		min-height: 0;
		flex: 1;
		flex-direction: column;
	}
</style>
