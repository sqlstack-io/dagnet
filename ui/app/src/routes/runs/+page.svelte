<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import UnreadableRuns from '@sqlstack/dagnet-ui/unreadable-runs.svelte';
	import { addToken } from '@sqlstack/dagnet-ui/runs-list';
	import type { RunsHost } from '@sqlstack/dagnet-ui/runs-list/host';
	import RunList from '@sqlstack/dagnet-ui/runs-list/run-list.svelte';
	import RunsToolbar from '@sqlstack/dagnet-ui/runs-list/runs-toolbar.svelte';
	import { createRunsState } from '@sqlstack/dagnet-ui/runs-list/state.svelte';
	import type { TokenKey } from '@sqlstack/dagnet-ui/runs-list/types';
	import { PRODUCT, to } from '$lib/app';
	import { person } from '$lib/person.svelte';
	import { runsClient, watchChanges } from '$lib/runs';

	/** Controls inside a row that act on their own rather than open the run. */
	const ROW_CONTROL = 'a, button, input, label, [data-control]';

	let now = $state(Date.now());
	$effect(() => {
		const tick = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(tick);
	});

	/** The first location target the person may view; `dgn server` serves one target per location. */
	const place = $derived(person.bootstrap?.access.locations[0] ?? null);
	const scope = $derived(place ? { locationId: place.location_id, target: place.target } : null);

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
		// Runs start, cancel and rerun from the asset scheduler until `dgn server` changes them.
		can: () => false,
		supports: () => false,
		client: {
			listRunRows: (s, query) => runsClient.listRunRows({ ...s, target: scope?.target ?? '' }, query),
			runTabCounts: (s, query) => runsClient.runTabCounts({ ...s, target: scope?.target ?? '' }, query),
			cancelRun: () => runsClient.cancelRun(),
			cancelMatchingRuns: () => runsClient.cancelMatchingRuns()
		},
		onChange: (handler) => (scope ? watchChanges(scope, handler) : () => {}),
		selectionHref: () => to('/runs'),
		cli: 'dgn',
		commandSelection: () => [],
		narrowingTag: (_, jobKey) => ({ text: 'partial', title: `Ran part of ${jobKey ?? 'the job'}` })
	};
	const list = createRunsState(host);
	const p = $derived(list.params);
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

<Topbar product={PRODUCT} title="Runs" />
<RunsToolbar {list} queued={undefined} />
<UnreadableRuns runs={list.unreadable} />
<RunList {list} onfilter={filterBy} {emptyText} />
