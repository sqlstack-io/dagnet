<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import PlayIcon from '@lucide/svelte/icons/play';
	import Topbar from '$lib/components/app-topbar.svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import RunTimeline from '@sqlstack/dagnet-ui/run-timeline.svelte';
	import UnreadableRuns from '@sqlstack/dagnet-ui/unreadable-runs.svelte';
	import { addToken } from '@sqlstack/dagnet-ui/runs-list';
	import type { RunsHost } from '@sqlstack/dagnet-ui/runs-list/host';
	import RunList from '@sqlstack/dagnet-ui/runs-list/run-list.svelte';
	import RunsToolbar from '@sqlstack/dagnet-ui/runs-list/runs-toolbar.svelte';
	import { createRunsState } from '@sqlstack/dagnet-ui/runs-list/state.svelte';
	import type { TokenKey } from '@sqlstack/dagnet-ui/runs-list/types';
	import { PRODUCT, to } from '$lib/app';
	import { person } from '$lib/person.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { runsClient, watchChanges } from '$lib/runs';
	import { readTimeline } from '$lib/timeline';
	import RunQueue from './run-queue.svelte';

	/** Controls inside a row that act on their own rather than open the run. */
	const ROW_CONTROL = 'a, button, input, label, [data-control]';

	let now = $state(Date.now());
	$effect(() => {
		const tick = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(tick);
	});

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
		connection: 'live',
		get userName() {
			return person.bootstrap?.access.name ?? null;
		},
		// A person cancels runs here and reruns them from their page; the server decides whether they may.
		can: (permission) => permission === 'run.cancel',
		supports: () => true,
		client: {
			listRunRows: (s, query) => runsClient.listRunRows({ ...s, target: scope?.target ?? '' }, query),
			runTabCounts: (s, query) => runsClient.runTabCounts({ ...s, target: scope?.target ?? '' }, query),
			cancelRun: (s, runId) => runsClient.cancelRun({ ...s, target: scope?.target ?? '' }, runId),
			cancelMatchingRuns: (s, query) => runsClient.cancelMatchingRuns({ ...s, target: scope?.target ?? '' }, query)
		},
		onChange: (handler) => (scope ? watchChanges(scope, handler) : () => {}),
		selectionHref: () => to('/runs'),
		cli: 'dgn',
		commandSelection: () => [],
		narrowingTag: (_, jobKey) => ({ text: 'partial', title: `Ran part of ${jobKey ?? 'the job'}` })
	};
	const list = createRunsState(host);
	const queue = createResource((s) => runsClient.listQueue(s), ['runs']);
	const p = $derived(list.params);
	let timelineQuery = $state('');
	const filtered = $derived(p.q.trim() !== '' || p.range !== 'any');
	const emptyText = $derived.by(() => {
		if (filtered) return 'No runs match these filters. Clear a filter or widen the date range.';
		if (p.tab === 'active') return 'Nothing is running or waiting right now.';
		if (p.tab === 'queued') return 'Nothing queued.';
		if (p.tab === 'failed') return 'No failed runs.';
		if (p.tab === 'cancelled') return 'No cancelled runs.';
		return 'No runs yet. Scheduled and sensor jobs list their runs here once they start.';
	});

	function filterBy(key: TokenKey, value: string) {
		list.update({ q: addToken(p.q, key, value), view: 'list' });
	}
</script>

<Topbar title="Runs">
	<Button size="bar" variant="default" disabled={!place.can('job.run')} title={place.can('job.run') ? undefined : 'Requires job.run'} onclick={() => goto(to('/plan'))}><PlayIcon class="size-3.5 fill-current stroke-none" />New run</Button>
</Topbar>
<RunsToolbar {list} queued={queue.data ? queue.data.length : queue.error ? null : undefined} />
{#if p.view === 'timeline'}
	<div class="timeline-page"><RunTimeline read={readTimeline} {to} bind:query={timelineQuery} /></div>
{:else if p.view === 'queue'}
	<UnreadableRuns runs={list.unreadable} />
	<RunQueue entries={queue.data ?? []} resource={queue} {now} />
{:else}
	<UnreadableRuns runs={list.unreadable} />
	<RunList {list} onfilter={filterBy} {emptyText} />
{/if}

<style>
	.timeline-page {
		display: flex;
		min-height: 0;
		flex: 1;
		flex-direction: column;
	}
</style>
