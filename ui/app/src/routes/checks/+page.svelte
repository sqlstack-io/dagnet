<script lang="ts">
	import BreakableName from '@sqlstack/ui-kit/breakable-name.svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import PlayIcon from '@lucide/svelte/icons/play';
	import RefreshCwIcon from '@lucide/svelte/icons/refresh-cw';
	import CheckList from '@sqlstack/dagnet-ui/check-list.svelte';
	import { outcomeOf, parseOutcomeFilter, type OutcomeFilter } from '@sqlstack/dagnet-ui/checks';
	import { shortName } from '@sqlstack/dagnet-ui/discovered-labels';
	import SelectionBar from '@sqlstack/dagnet-ui/selection/selection-bar.svelte';
	import { createSelection } from '@sqlstack/dagnet-ui/selection/state.svelte';
	import Topbar from '$lib/components/app-topbar.svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import { countBy } from '@sqlstack/ui-kit/list/count-by';
	import ListToolbar from '@sqlstack/ui-kit/list/list-toolbar.svelte';
	import SegmentedFilter from '@sqlstack/ui-kit/list/segmented-filter.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import { PRODUCT, openRow, to } from '$lib/app';
	import { listChecks, mergeChecks, type AssetCheck } from '$lib/checks';
	import { useNow } from '$lib/now.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { planHref } from '$lib/plan';

	const checks = createResource(listChecks, () => place.snapshot ? ['runs', 'snapshot'] : ['node_status', 'snapshot'], { merge: mergeChecks });
	const now = useNow();
	const all = $derived(checks.data ?? []);
	let query = $state(page.url.searchParams.get('q') ?? '');
	let outcomeFilter = $state<OutcomeFilter>(parseOutcomeFilter(page.url.searchParams.get('outcome')));
	// The nodes checked, as `dgn build -s` reads a selection.
	const selection = createSelection({ url: true });

	const bucket = (c: AssetCheck): Exclude<OutcomeFilter, 'all' | 'ignored'> => {
		const o = outcomeOf(c);
		return o === 'fail' || o === 'error' ? 'failing' : o === 'warn' ? 'warn' : o === 'pass' ? 'pass' : 'other';
	};
	const filtered = $derived(
		all.filter((c) => {
			if (outcomeFilter !== 'all' && outcomeFilter !== 'ignored' && bucket(c) !== outcomeFilter) return false;
			if (!c.reads.some((key) => selection.has(key)) && !selection.has(c.id)) return false;
			const q = query.trim().toLowerCase();
			return !q || [c.name, ...c.checks].some((s) => s.toLowerCase().includes(q));
		})
	);
	const byBucket = $derived(countBy(all, bucket));
	const counts = $derived({ all: all.length, failing: byBucket.get('failing') ?? 0, warn: byBucket.get('warn') ?? 0, pass: byBucket.get('pass') ?? 0, other: byBucket.get('other') ?? 0, ignored: 0 });
	const outcomeOptions: { value: OutcomeFilter; label: string }[] = [
		{ value: 'all', label: 'All' },
		{ value: 'failing', label: 'Failing' },
		{ value: 'pass', label: 'Passing' },
		{ value: 'other', label: 'Not checked yet' }
	];
	const checked = $derived([...new Set(all.flatMap((c) => c.reads))].sort());
	const byNode = $derived(countBy(all.flatMap((c) => c.reads), (k) => k));
	const columns: TableColumn[] = [
		{ id: 'checks', label: 'Checks', width: '30%', truncate: false },
		{ id: 'severity', label: 'Severity', width: '90px' }
	];
	const refusal = $derived(place.can('job.run') ? null : 'Requires job.run');
	/** Runs the visible checks: all of them when nothing narrows the list. */
	const runSelect = $derived(filtered.length === all.length ? 'kind:check' : filtered.map((c) => c.id).join(' '));
</script>

<Topbar title="Checks">
	<Button variant="ghost" size="icon-bar" onclick={() => checks.refresh()} title="Read the checks again" aria-label="Refresh"><RefreshCwIcon /></Button>
	<span title={refusal ?? 'Open the plan for running the checks listed'}>
		<Button size="bar" variant="default" disabled={refusal !== null || !filtered.length} onclick={() => goto(to(planHref({ select: runSelect, exclude: '' })))}><PlayIcon class="size-3.5 fill-current stroke-none" />Run checks</Button>
	</span>
</Topbar>

<SelectionBar {selection} names={checked.map((k) => ({ value: shortName(k), hint: '', count: byNode.get(k) ?? 0 }))} total={checked.length} build={false} />
<ListToolbar
	loading={checks.data === undefined}
	bind:query
	placeholder="Search checks and assets"
	total="{counts.pass} of {counts.all} passing"
	counts={[{ tone: 'var(--sb-error)', count: counts.failing, label: 'failing' }]}
>
	{#snippet filters()}
		<SegmentedFilter loading={checks.data === undefined} bind:value={outcomeFilter} options={outcomeOptions.map((o) => ({ ...o, count: counts[o.value] }))} />
	{/snippet}
</ListToolbar>

<CheckList {checks} {filtered} now={now.value} opensCheck={() => true} {openRow} {to} detailColumns={columns} results={false}>
	{#snippet details(c: AssetCheck)}
		<td><span class="assets">{#each c.reads as key (key)}<a class="link" href={to(`/catalog/${encodeURIComponent(key)}`)}><BreakableName text={shortName(key)} /></a>{/each}</span></td>
		<td class="muted capitalize">{c.severity}</td>
	{/snippet}
</CheckList>

<style>
	.assets {
		display: flex;
		flex-wrap: wrap;
		gap: 8px;
		font: 12px var(--font-mono);
	}
	.link {
		min-width: 0;
		color: var(--primary);
	}
</style>
