<script lang="ts" generics="N extends CatalogNode">
	import BreakableName from '@sqlstack/ui-kit/breakable-name.svelte';
	import type { Snippet } from 'svelte';
	import { managedLoaders, folderOf } from '../lineage/catalog-graph';
	import { countBy } from '@sqlstack/ui-kit/list/count-by';
	import ListToolbar from '@sqlstack/ui-kit/list/list-toolbar.svelte';
	import SegmentedFilter from '@sqlstack/ui-kit/list/segmented-filter.svelte';
	import ChoiceFilter from '@sqlstack/ui-kit/list/choice-filter.svelte';
	import { selectionHost } from '../selection/host';
	import SelectionBar from '../selection/selection-bar.svelte';
	import { createSelection, type SelectionState } from '../selection/state.svelte';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import RelativeTime from '@sqlstack/ui-kit/list/relative-time.svelte';
	import StaleBadges from './stale-badges.svelte';
	import FolderTree from './folder-tree-view.svelte';
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';
	import { statusLabel } from './build-status';
	import { shortName } from '../discovered-labels';
	import { iconOf } from './vocabulary';
	import type { CatalogNode } from './types';
	import type { CatalogListHost } from './list-host';

	// The catalog: every node of the current snapshot as a list or a folder tree, narrowed by the selection bar, a
	// kind, a status and a search. The page's top bar is the host's, given what the list shows.
	let { host, topbar, selection: given }: {
		host: CatalogListHost<N>;
		topbar: Snippet<[{ selection: SelectionState; shown: readonly N[]; narrowed: boolean }]>;
		/** A selection the page already made; otherwise the list makes its own, kept in the address. */
		selection?: SelectionState;
	} = $props();
	// The host lives as long as the page, so its parts are read once.
	// svelte-ignore state_referenced_locally
	const { catalog, vocabulary, kindTabs, url } = host;

	const statuses = vocabulary.statuses;
	const nodeNoun = selectionHost().nodeNoun?.trim() || 'node';

	const all = $derived(catalog.data ?? []);
	const byKindTab = $derived(countBy(all, (n) => kindTabs.of(n.kind)));

	const params = url.searchParams;
	let query = $state(params.get('q') ?? '');
	let kindFilter = $state<string>(kindTabs.parse(params.get('kind')) ?? 'all');
	const statusKeys = statuses?.choices.map((s) => s.value) ?? ['stale', 'changed', 'behind', 'failed', 'warn'];
	// `?status=` comes from links such as a folder's failed count; `?stale=1` from older ones.
	let statusFilter = $state<string[]>([...(!statuses && params.get('stale') ? ['stale' as const] : []), ...statusKeys.filter((s) => params.getAll('status').includes(s))]);
	// The nodes grouped by folder, as a tree, or listed; kept in `?view=`.
	let byFolder = $state(!statuses && params.get('view') === 'folders');
	async function showFolders(on: boolean) {
		byFolder = on;
		const next = new URL(host.url);
		if (on) next.searchParams.set('view', 'folders');
		else next.searchParams.delete('view');
		await host.replaceUrl(next);
	}
	/** Opens a folder's nodes, or its nodes of one status, in the list. The view leaves the URL first, so the
	 *  selection bar then writes its selection onto that URL, after it, not at the same time. */
	async function openFolder(select: string, status: string | null) {
		statusFilter = status ? [status] : [];
		await showFolders(false);
		selection.select = select;
	}
	// What `sqb build -s … --exclude …` selects, kept in the URL; Status only changes the view.
	const loaders = $derived(managedLoaders(all));
	// svelte-ignore state_referenced_locally
	const selection = given ?? createSelection({ url: true, loaders: () => loaders });
	const selectionNames = $derived(all.map((n) => ({ value: shortName(n.key), hint: folderOf(n) })));

	const matchesStatus = (n: N, f: string) => statuses ? statuses.of(n.key) === f :
		(f === 'stale' && (n.status === 'changed' || n.status === 'behind')) ||
		(f === 'changed' && n.status === 'changed') ||
		(f === 'behind' && n.status === 'behind') ||
		(f === 'failed' && n.status === 'failed') ||
		(f === 'warn' && n.lastOutcome === 'warn');

	const kinds = $derived(kindTabs.ids.filter((k) => byKindTab.has(k)));
	/** A server that reports no status, or no staleness, leaves them unknown, and the list leaves their columns out. */
	const showBuildState = $derived(!!statuses || all.some((n) => n.status !== null));
	const showStale = $derived(all.some((n) => n.stale !== null));
	const showChecks = $derived(all.some((n) => n.checks !== null));
	const linksNodes = $derived(all.length > 0 && host.nodeHref(all[0].key) !== null);

	const filtered = $derived.by(() => {
		// Read once for the whole list: each read of a host prop is a call, and the list can hold 10,000 nodes.
		const filter = host.filter;
		const q = query.trim().toLowerCase();
		return all.filter((n) => {
			if (!selection.has(n.key)) return false;
			if (kindFilter !== 'all' && kindTabs.of(n.kind) !== kindFilter) return false;
			if (filter && !filter.keep(n)) return false;
			// A filter whose control is hidden, for example from a shared link, never narrows the list.
			if (showBuildState && statusFilter.length && !statusFilter.some((f) => matchesStatus(n, f))) return false;
			return !q || [n.key, n.description, n.kindLine, ...n.tags].some((s) => s.toLowerCase().includes(q));
		});
	});

	const statusOptions = statuses?.choices ?? [
		{ value: 'stale', label: 'Stale' },
		{ value: 'changed', label: 'Stale · changed' },
		{ value: 'behind', label: 'Stale · behind' },
		{ value: 'failed', label: 'Last build failed' },
		{ value: 'warn', label: 'Last build warned' }
	];
	/** The status filters a node matches, as `matchesStatus` gives them, in one call. */
	const statusesOf = (n: N): string[] => {
		if (statuses) {
			const value = statuses.of(n.key);
			return value === null ? [] : [value];
		}
		const out: string[] = [];
		if (n.status === 'changed') out.push('stale', 'changed');
		else if (n.status === 'behind') out.push('stale', 'behind');
		else if (n.status === 'failed') out.push('failed');
		if (n.lastOutcome === 'warn') out.push('warn');
		return out;
	};
	const byStatus = $derived(countBy(all, statusesOf));
	const counts = $derived({ failed: byStatus.get('failed') ?? 0, warn: byStatus.get('warn') ?? 0, changed: byStatus.get('changed') ?? 0, behind: byStatus.get('behind') ?? 0 });

	const tableColumns = $derived<TableColumn[]>([
		{ id: 'name', label: 'Name', minWidth: 240, truncate: false },
		{ id: 'kind', label: 'Kind', width: '190px', truncate: false },
		...(showBuildState ? [{ id: 'outcome', label: statuses ? 'Status' : 'Last outcome', width: '150px' }] : []),
		...(showStale ? [{ id: 'stale', label: 'Stale', width: '230px', truncate: false }] : []),
		...(showChecks ? [{ id: 'checks', label: 'Checks', width: '90px', align: 'right' as const }] : []),
		{ id: 'built', label: host.builtLabel ?? 'Last built', width: '140px' }
	]);

	const narrowed = $derived(filtered.length !== all.length);
</script>

{@render topbar({ selection, shown: filtered, narrowed })}


<SelectionBar {selection} names={selectionNames} total={all.length}>
	{#snippet view()}
		{#if showBuildState}<ChoiceFilter multiple label="Status" bind:values={statusFilter} options={statusOptions.filter((o) => statuses || showStale || o.value === 'failed' || o.value === 'warn').map((o) => ({ ...o, count: byStatus.get(o.value) ?? 0 }))} />{/if}
		{@render host.filter?.control()}
	{/snippet}
</SelectionBar>
<ListToolbar
	loading={catalog.data === undefined}
	bind:query
	placeholder="Search catalog"
	total="{filtered.length} of {all.length} {nodeNoun}s"
	counts={statuses ? statuses.choices.map(({ value, label, tone }) => ({ label, tone, count: byStatus.get(value) ?? 0 })) : showBuildState
		? [
				{ tone: 'var(--sb-stale)', count: counts.changed, label: 'changed' },
				{ tone: 'var(--sb-behind)', count: counts.behind, label: 'behind' },
				{ tone: 'var(--sb-error)', count: counts.failed, label: 'failed' }
			]
		: []}
>
	{#snippet filters()}
		{#if showBuildState && !statuses}<SegmentedFilter label="Show" value={byFolder ? 'folders' : 'nodes'} options={[{ value: 'nodes', label: 'Nodes' }, { value: 'folders', label: 'By folder' }]} onselect={(v) => showFolders(v === 'folders')} />{/if}
		<SegmentedFilter loading={catalog.data === undefined}
			bind:value={kindFilter}
			options={[{ value: 'all', label: 'All', count: all.length }, ...kinds.map((k) => ({ value: k, label: kindTabs.label(k), count: byKindTab.get(k) ?? 0 }))]}
		/>
	{/snippet}
</ListToolbar>

{#if byFolder && showBuildState}
	<FolderTree nodes={filtered} {linksNodes} onopen={openFolder} {vocabulary} to={host.to} nodeHref={(key) => host.to(host.nodeHref(key) ?? '')} readOnly={host.readOnly} />
{:else}
<DataTable phone={{ name: 'title', outcome: 'status' }} class="catalog" rowHeight={52} wrapRows columns={tableColumns} rows={filtered} key={(n) => n.key} resource={catalog} empty={all.length ? `No ${nodeNoun}s match the filter.` : 'Nothing deployed yet.'}>
	{#snippet row(n)}
				{@const Glyph = iconOf(vocabulary, n.icon)}
				{@const href = host.nodeHref(n.key)}
				<tr onclick={(e) => href && host.openRow(e, href)}>
					<td>
						<div class="cell-name">
							<Glyph size={15} strokeWidth={1.75} />
							<div class="min-w-0">
								{#if href}<a href={host.to(href)} title={n.key}><BreakableName text={shortName(n.key)} /></a>{:else}<span class="mono" title={n.key}><BreakableName text={shortName(n.key)} /></span>{/if}
								<div class="cell-desc">{n.description}</div>
							</div>
						</div>
					</td>
					<td class="muted">{n.kindLine}{#if n.group}<div class="cell-desc group-name"><BreakableName text={n.group} /></div>{/if}</td>
					{#if showBuildState}
					<td>
						{#if n.kind === 'source' && !statuses}
							{#if n.sourceFreshness?.status}<StatusLabel tone={n.sourceFreshness.status === 'pass' ? 'var(--sb-success)' : n.sourceFreshness.status === 'warn' ? 'var(--sb-warning)' : 'var(--sb-error)'} label="Freshness {n.sourceFreshness.status}" />
							{:else}<span class="muted">External</span>{/if}
						{:else if statusLabel(n, statuses)}
							{@const s = statusLabel(n, statuses)!}
							<StatusLabel tone={s.tone} label={s.label} />
						{:else}<span class="muted">—</span>{/if}
					</td>
					{/if}
					{#if showStale}<td><StaleBadges reasons={n.stale ?? []} empty="—" /></td>{/if}
					{#if showChecks}
					<td class="num" style:color={n.checks?.failing ? 'var(--sb-error)' : n.checks?.warning ? 'var(--sb-warning)' : 'var(--muted-foreground)'}>
						{n.checks?.total ? `${n.checks.passing} / ${n.checks.total}` : '—'}
					</td>
					{/if}
					<td>
						{#if n.kind === 'source' && !statuses}
							<RelativeTime value={n.sourceFreshness?.loadedAt ? `loaded ${formatAgo(n.sourceFreshness.loadedAt, host.now)}` : '—'} exact={formatStamp(n.sourceFreshness?.loadedAt)} />
						{:else if host.built?.(n)}
							{@const built = host.built(n)!}
							<RelativeTime value={formatAgo(built.at, host.now)} exact={built.title} />
						{:else if n.statusAt}
							<RelativeTime value={formatAgo(n.statusAt, host.now)} exact={host.builtTitle?.(n) ?? formatStamp(n.statusAt)} />
						{:else}<span class="muted">Never</span>{/if}
					</td>
				</tr>
	{/snippet}
</DataTable>
{/if}

<style>
	:global(.catalog) .cell-name a,
	:global(.catalog) .cell-name .mono {
		display: block;
	}

	.cell-desc.group-name {
		white-space: normal;
	}
	:global(.catalog .stale-badges) {
		row-gap: 2px;
	}
	:global(.catalog .stale-badges .badge) {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
	}
</style>
