<script lang="ts">
	// The catalog's folders as a tree that expands in place. Each folder shows where its nodes stand,
	// its subfolders' included; sorting applies within each level. An open folder lists its subfolders,
	// then its own nodes (the first 20, then a link to the rest). Clicking anywhere on a folder's label
	// opens or closes it, except on its name, which, like each count, opens those nodes in the catalog.
	import BreakableName from '@sqlstack/ui-kit/breakable-name.svelte';
	import type { CatalogNode } from './types';
	import { iconOf, type CatalogVocabulary } from './vocabulary';
	import { folderPaths, folderTree, visibleTreeRows, type FolderNode, type FolderSort, type TreeRow } from './folder-tree';
	import { needsAttention } from './folders';
	import { statusLabel } from './build-status';
	import { shortName } from '../discovered-labels';
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import { tableMinWidth, type TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import FolderIcon from '@lucide/svelte/icons/folder';
	import FolderOpenIcon from '@lucide/svelte/icons/folder-open';

	let {
		nodes,
		linksNodes = true,
		onopen,
		vocabulary,
		to,
		nodeHref,
		readOnly = false
	}: {
		nodes: readonly CatalogNode[];
		vocabulary: CatalogVocabulary;
		/** A link inside the app. */
		to: (path: string) => string;
		/** A node's own page. */
		nodeHref: (key: string) => string;
		/** Nothing can be selected, as in a demo: folders only open and close. */
		readOnly?: boolean;
		/** Whether a node's name opens its page. */
		linksNodes?: boolean;
		/** Opens nodes in the catalog's list, by selection and optionally one status. */
		onopen: (selection: string, status: string | null) => void;
	} = $props();

	// Draw each host glyph once, rather than mounting an icon component for every scrolled row.
	const prefix = $props.id();
	const glyphs = $derived(new Map([...new Set(Object.values(vocabulary.icons))].map((glyph, i) => [glyph, `${prefix}-${i}`])));
	const NODE_LIMIT = 20;
	// Leave room for the name even in a narrow column with deeply nested folders.
	const indent = (depth: number) => Math.min(depth, 4) * 18;
	let sort = $state<FolderSort>('urgency');
	let reverse = $state(false);
	let attentionOnly = $state(false);
	let expanded = $state<ReadonlySet<string>>(new Set());
	const tree = $derived(folderTree(nodes, vocabulary));
	const rows = $derived(visibleTreeRows(tree, { expanded, sort, reverse, attentionOnly, listNodes: true, nodeLimit: NODE_LIMIT }));
	const needing = $derived(tree.filter(needsAttention).length);

	const columns: TableColumn[] = [
		{ id: 'group', label: '', minWidth: 260, truncate: false },
		{ id: 'bar', label: '', width: '160px', truncate: false },
		{ id: 'current', label: '', width: '104px', align: 'right' },
		{ id: 'changed', label: '', width: '96px', align: 'right' },
		{ id: 'behind', label: '', width: '96px', align: 'right' },
		{ id: 'failed', label: '', width: '96px', align: 'right' }
	];
	let box = $state<DOMRectReadOnly>();
	const fixedWidth = tableMinWidth(columns.slice(1), 0);
	// Reserve the icon, padding and deepest indentation before counting monospace characters.
	const fits = $derived((Math.max(260, (box?.width ?? 0) - fixedWidth) - 160) / 8);
	const LABELS: Record<string, string> = { group: 'Folder', current: 'Current', changed: 'Changed', behind: 'Behind', failed: 'Failed' };
	const COUNTS = [
		{ id: 'changed', tone: 'var(--sb-stale)' },
		{ id: 'behind', tone: 'var(--sb-behind)' },
		{ id: 'failed', tone: 'var(--sb-error)' }
	] as const;

	function toggle(path: string) {
		const next = new Set(expanded);
		if (!next.delete(path)) next.add(path);
		expanded = next;
	}
	/** A click on a folder's label, outside its links and button, opens or closes it; selecting text in it does not. */
	function labelClick(e: MouseEvent, row: Extract<TreeRow, { kind: 'folder' }>) {
		if (!row.expandable || e.button !== 0) return;
		const target = e.target as Element;
		if (target.closest('a[href], button')) return;
		const selection = window.getSelection();
		if (selection && !selection.isCollapsed && (e.currentTarget as Node).contains(selection.anchorNode)) return;
		toggle(row.folder.path);
	}
	function sortBy(id: FolderSort) {
		if (sort === id) reverse = !reverse;
		else [sort, reverse] = [id, false];
	}
	const arrow = (id: string) => (sort === id ? (reverse ? ' ↑' : ' ↓') : '');
	const href = (selection: string, status: string | null = null) => to(`/catalog?${new URLSearchParams({ select: selection, ...(status ? { status } : {}) })}`);
	function open(e: MouseEvent, selection: string, status: string | null = null) {
		if (readOnly || e.metaKey || e.ctrlKey || e.shiftKey || e.button !== 0) return;
		e.preventDefault();
		onopen(selection, status);
	}
	/** A folder's own nodes as a selection: the folder itself when it has no subfolders. */
	const ownSelection = (f: FolderNode) => (f.children.length ? [...new Set(f.members.map((n) => shortName(n.key)))].join(' ') : f.selection);
	const nodeState = (n: CatalogNode): { label: string; tone: string } => statusLabel(n) ?? { label: '—', tone: 'var(--muted-foreground)' };
	const rowKey = (r: TreeRow) => (r.kind === 'folder' ? `f:${r.folder.path}` : r.kind === 'node' ? `n:${r.node.key}` : `m:${r.folder.path}`);
</script>

<div class="folder-tree" data-testid="folder-tree" bind:contentRect={box}>
	<svg class="hidden" aria-hidden="true"><defs>
		{#each glyphs as [Glyph, id] (id)}<g {id}><Glyph size={13} strokeWidth={1.75} /></g>{/each}
	</defs></svg>
	<div class="tree-bar">
		<span class="count">{tree.length} folders · <b class:warn={needing > 0}>{needing} need attention</b></span>
		<label class="only"><input type="checkbox" class="sb-check" bind:checked={attentionOnly} />Needs attention only</label>
		{#if sort !== 'urgency' || reverse}<Button variant="ghost" size="sm" onclick={() => ([sort, reverse] = ['urgency', false])}>Most urgent first</Button>{/if}
		<Button variant="ghost" size="sm" onclick={() => (expanded = new Set(folderPaths(tree)))}>Expand all</Button>
		<Button variant="ghost" size="sm" disabled={!expanded.size} onclick={() => (expanded = new Set())}>Collapse all</Button>
	</div>
	<DataTable class="folders static" rowHeight={36} wrapRows {columns} {rows} key={rowKey} label="Folders" empty={attentionOnly ? 'No folder needs attention.' : 'Nothing deployed yet.'}>
		{#snippet head(c)}
			{#if c.id !== 'bar'}
				<Button variant="ghost" size="inline" class="sort" aria-label="Sort by {LABELS[c.id]}" onclick={() => sortBy(c.id as FolderSort)}>{LABELS[c.id]}{arrow(c.id)}</Button>
			{/if}
		{/snippet}
		{#snippet row(r)}
			{#if r.kind === 'folder'}
				{@const f = r.folder}
				{@const openFolder = r.expanded}
				<tr class:quiet={!needsAttention(f)} class:expandable={r.expandable} data-path={f.path} aria-level={f.depth + 1} onclick={(e) => labelClick(e, r)}>
					<td class="label" data-testid="folder-label">
						<div class="inner" style:padding-left="{indent(f.depth)}px">
							{#if r.expandable}
								<Button variant="ghost" size="icon-xs" class="chev {openFolder ? 'open' : ''}" aria-expanded={openFolder} aria-label="{openFolder ? 'Collapse' : 'Expand'} {f.path}" onclick={() => toggle(f.path)} data-testid="folder-toggle"><ChevronRightIcon /></Button>
							{:else}
								<span class="chev-space"></span>
							{/if}
							{#if openFolder}<FolderOpenIcon size={14} class="ficon" />{:else}<FolderIcon size={14} class="ficon" />{/if}
							<!-- The demo selects nothing, so its folder names and counts link to no catalog of them. -->
							<a href={readOnly ? undefined : href(f.selection)} onclick={(e) => open(e, f.selection)} title={readOnly ? undefined : `Open ${f.path} in the catalog`} data-testid="folder-name"><BreakableName text={f.group} fits={Math.max(14, fits - 10)} /></a>
							{#if !openFolder && f.children.length}<small>{f.children.length} subfolders</small>{/if}
						</div>
					</td>
					<td>
						<span class="gbar" title="{f.current} of {f.total} current">
							<i style:width="{(f.current / f.total) * 100}%" style:background="var(--sb-success)"></i>
							<i style:width="{(f.changed / f.total) * 100}%" style:background="var(--sb-stale)"></i>
							<i style:width="{(f.failed / f.total) * 100}%" style:background="var(--sb-error)"></i>
						</span>
					</td>
					<td class="num"><b>{f.current}/{f.total}</b></td>
					{#each COUNTS as c (c.id)}
						{@const n = f[c.id]}
						<td class="num">{#if n}<a href={readOnly ? undefined : href(f.selection, c.id)} onclick={(e) => open(e, f.selection, c.id)} style:color={c.tone} title={readOnly ? undefined : `Open its ${n} ${c.id} nodes in the catalog`} data-testid="folder-count-{c.id}">{n}</a>{:else}<span class="dash">—</span>{/if}</td>
					{/each}
				</tr>
			{:else if r.kind === 'node'}
				{@const n = r.node}
				{@const state = nodeState(n)}
				<tr class="leaf">
					<td class="wrap">
						<div class="inner" style:padding-left="{indent(r.depth) + 22}px">
							<svg width="13" height="13" class="ficon" aria-hidden="true"><use href="#{glyphs.get(iconOf(vocabulary, n.icon))}" /></svg>
							<a class="mono" href={linksNodes ? nodeHref(n.key) : undefined} title={n.key}><BreakableName text={shortName(n.key)} {fits} /></a>
						</div>
					</td>
					<td class="wrap state" style:color={state.tone}>{state.label}</td>
					<td colspan="4"></td>
				</tr>
			{:else}
				<tr class="leaf">
					<td>
						<div class="inner" style:padding-left="{indent(r.folder.depth + 1) + 22}px">
							<a class="more" href={readOnly ? undefined : href(ownSelection(r.folder))} onclick={(e) => open(e, ownSelection(r.folder))} data-testid="folder-more">{r.hidden} more in <BreakableName text={r.folder.group} />{readOnly ? '' : ' →'}</a>
						</div>
					</td>
					<td></td>
					<td></td>
					<td></td>
					<td></td>
					<td></td>
				</tr>
			{/if}
		{/snippet}
	</DataTable>
</div>

<style>
	.folder-tree { display: flex; min-height: 0; flex: 1; flex-direction: column; }
	/* Lined up with the table: the same 20 px edges as its first and last cells. */
	.tree-bar { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 14px; padding: 6px 20px; border-bottom: 1px solid var(--border); color: var(--muted-foreground); font-size: 12.5px; }
	.count b { font-weight: 500; }
	.count b.warn { color: var(--sb-warning); }
	.only { display: flex; align-items: center; gap: 6px; margin-right: auto; }
	:global(.folders) td { height: 36px; padding-block: 0 !important; }
	:global(.folders .sort) { color: inherit; font-size: 12px; font-weight: 500; }
	:global(.folders .sort:hover) { color: var(--foreground); }
	/* A folder that opens: its name underlines on the row's hover (the shared `expandable` rules do the rest). */
	tr:global(.expandable):hover .label a { text-decoration: underline; }
	.inner { display: flex; min-width: 0; align-items: center; gap: 6px; }
	.inner a, .inner .mono { min-width: 0; overflow-wrap: anywhere; }
	.label a:hover, .leaf a[href]:hover { color: var(--primary); text-decoration: underline; }
	.inner small { flex-shrink: 0; color: var(--sb-text-faint); font-size: 11.5px; }
	.inner :global(.chev svg) { transition: transform 0.12s; }
	.inner :global(.chev.open svg) { transform: rotate(90deg); }
	.chev-space { width: 20px; flex-shrink: 0; }
	.inner :global(.ficon) { flex-shrink: 0; color: var(--sb-text-faint); }
	tr.quiet .label a { color: var(--muted-foreground); }
	.gbar { display: flex; width: 100%; height: 5px; overflow: hidden; border-radius: var(--radius); background: var(--inner-line); }
	.gbar i { display: block; height: 100%; }
	.num a { font-weight: 600; }
	.num a[href]:hover { text-decoration: underline; }
	.dash { color: var(--sb-text-faint); }
	.state { font-size: 12px; }
	.mono { font-family: var(--font-mono); font-size: 11.5px; }
	.more { color: var(--primary); font-size: 12px; }
	@media (prefers-reduced-motion: reduce) { .inner :global(.chev svg) { transition: none; } }
</style>
