<script lang="ts">
	// A clone or janitor job's plan: what its run would do to each node, from the location, changing nothing.
	import BreakableName from '@sqlstack/ui-kit/breakable-name.svelte';
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import Loading from '@sqlstack/ui-kit/loading.svelte';
	import RotateCwIcon from '@lucide/svelte/icons/rotate-cw';
	import { noun } from '@sqlstack/ui-kit/counts';
	import ListToolbar from '@sqlstack/ui-kit/list/list-toolbar.svelte';
	import SegmentedFilter from '@sqlstack/ui-kit/list/segmented-filter.svelte';
	import { cloneRows, cloneTree, groupKeys, matchesQuery, nameOf, type CloneGroup, type CloneRow, type PlannedNode, type WorkPlan } from './clone-groups';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import DatabaseIcon from '@lucide/svelte/icons/database';
	import FolderIcon from '@lucide/svelte/icons/folder';
	import FolderOpenIcon from '@lucide/svelte/icons/folder-open';

	type Props = {
		/** Look up a plan key in the host's catalog, returning '' for unlisted nodes. */
		folderOfNode: (key: string) => string;
		nodeHref: (key: string) => string;
		plannedActionLabel: Readonly<Record<string, string>>;
		command: 'clone' | 'janitor';
		/** The plan, or null while it is asked for or when it can't be. */
		work: WorkPlan | null;
		planning: boolean;
		/** The plan failed; the page shows why, and this offers to plan again. */
		failed: boolean;
		/** The permission previewing needs, when the person lacks it. */
		missing: string | null;
		onreplan: () => void;
	};
	let { command, work, planning, failed, missing, onreplan, folderOfNode, nodeHref, plannedActionLabel }: Props = $props();

	/** Sources first, then seeds, then everything else, each in the plan's order. */
	const rank = (n: PlannedNode) => (n.node.startsWith('source:') ? 0 : n.node.startsWith('seed:') ? 1 : 2);
	const nodes = $derived(work ? [...work.nodes].sort((a, b) => rank(a) - rank(b)) : []);
	/** Janitor counts by action, in the order the actions first appear. */
	const counts = $derived.by(() => {
		const out = new Map<string, number>();
		for (const n of nodes) out.set(n.action, (out.get(n.action) ?? 0) + 1);
		return [...out];
	});
	const columns = $derived<TableColumn[]>(
		command === 'clone'
			? [
					{ id: 'node', label: 'Node', minWidth: 200, truncate: false },
					{ id: 'action', label: 'Action', width: '180px', truncate: false },
					{ id: 'where', label: 'From → to', width: '40%', truncate: false }
				]
			: [
					{ id: 'node', label: 'Object', minWidth: 200, truncate: false },
					{ id: 'action', label: 'Action', width: '180px', truncate: false }
				]
	);
	// ---- a clone: its nodes by the schema they go into, then by folder, with a search and an action filter ----
	let query = $state('');
	let action = $state('all');
	const actionCounts = $derived([...counts].sort((a, b) => b[1] - a[1]));
	const matching = $derived(nodes.filter((n) => (action === 'all' || n.action === action) && matchesQuery(n, folderOfNode(n.node), query)));
	const tree = $derived(cloneTree(matching, folderOfNode));
	/** Open groups; a small clone opens whole, a large one shows its schemas. */
	let opened = $state<ReadonlySet<string> | null>(null);
	const open = $derived(opened ?? new Set(nodes.length <= 60 ? groupKeys(tree) : []));
	const filtering = $derived(!!query.trim() || action !== 'all');
	const rows = $derived(cloneRows(tree, filtering ? 'all' : open));
	function toggle(g: CloneGroup) {
		const next = new Set(open);
		if (!next.delete(g.key)) next.add(g.key);
		opened = next;
	}
	// Leave room for the name, chevron and count even in the 200px column.
	const indent = (depth: number) => Math.min(depth, 4) * 18;
	const rowKey = (r: CloneRow) => (r.kind === 'group' ? r.group.key : `n:${r.node.node}`);
	const actionText = (g: CloneGroup) =>
		[...g.actions]
			.sort((a, b) => b[1] - a[1])
			.map(([a, n]) => `${n.toLocaleString()} ${plannedActionLabel[a] ?? a}`)
			.join(' · ');

	const keptColumns: TableColumn[] = [
		{ id: 'name', label: 'Kept', minWidth: 200, truncate: false },
		{ id: 'reason', label: 'Why', width: '50%', truncate: false }
	];
</script>

<div class="work-plan" data-testid="work-plan" data-command={command}>
	{#if missing}
		<p class="faint note" data-testid="work-plan-permission">Previewing a {command} needs {missing} here, as running it does.</p>
	{:else if !work}
		<div class="note">
			{#if planning}<Loading />{:else if failed}<Button variant="ghost" size="sm" onclick={onreplan} data-testid="work-plan-retry"><RotateCwIcon />Plan again</Button>{/if}
		</div>
	{:else}
		<div class="summary" data-testid="work-plan-summary">
			{#if work.command === 'clone'}
				<span><b>{nodes.length.toLocaleString()}</b> {noun(nodes.length, 'node')} from <b class="mono"><BreakableName text={work.from} /></b> into <b class="mono"><BreakableName text={work.to} /></b></span>
			{:else if counts.length}
				<span>{#each counts as [action, count], i (action)}{i ? ' · ' : ''}<b>{count.toLocaleString()}</b> to {plannedActionLabel[action] ?? action}{/each}</span>
			{:else}
				<span>Nothing to clean up</span>
			{/if}
			<Button variant="ghost" size="sm" class="ml-auto" onclick={onreplan} disabled={planning}><RotateCwIcon class={planning ? 'animate-spin' : ''} />{planning ? 'Planning…' : 'Plan again'}</Button>
		</div>
		{#if work.command === 'janitor' && work.blockedSchemas.length}
			<p class="blocked" data-testid="work-plan-blocked">Cleans nothing: loaders write to <BreakableName text={work.blockedSchemas.join(', ')} />.</p>
		{/if}
		{#if work.command === 'clone' && nodes.length}
			<div class="clone" data-testid="clone-plan">
				<ListToolbar bind:query placeholder="Search nodes, folders or relations" total="{matching.length.toLocaleString()} of {nodes.length.toLocaleString()}">
					{#snippet filters()}
						{#if actionCounts.length > 1}
							<SegmentedFilter label="Action" bind:value={action} options={[{ value: 'all', label: 'All', count: nodes.length }, ...actionCounts.map(([a, n]) => ({ value: a, label: plannedActionLabel[a] ?? a, count: n }))]} />
						{/if}
					{/snippet}
					{#snippet actions()}
						{#if !filtering}
							<Button variant="ghost" size="sm" onclick={() => (opened = new Set(groupKeys(tree)))}>Expand all</Button>
							<Button variant="ghost" size="sm" disabled={!open.size} onclick={() => (opened = new Set())}>Collapse all</Button>
						{/if}
					{/snippet}
				</ListToolbar>
				<DataTable class="static compact clone-groups" embedded wrapRows {columns} {rows} key={rowKey} rowHeight={32} label="Clone plan" empty="No node matches.">
					{#snippet row(r)}
						{#if r.kind === 'group'}
							{@const g = r.group}
							<tr class="group expandable" data-testid="clone-group" data-kind={g.kind} data-key={g.key} aria-level={g.depth + 1} onclick={(e) => !filtering && !(e.target as Element).closest('a, button') && toggle(g)}>
								<td>
									<div class="inner" style:padding-left="{indent(g.depth)}px">
										{#if filtering}<span class="chev-space"></span>{:else}<Button variant="ghost" size="icon-xs" class="chev {r.expanded ? 'open' : ''}" aria-expanded={r.expanded} aria-label="{r.expanded ? 'Collapse' : 'Expand'} {g.name}" onclick={() => toggle(g)}><ChevronRightIcon /></Button>{/if}
										{#if g.kind === 'schema'}<DatabaseIcon size={13} class="gicon" />{:else if r.expanded}<FolderOpenIcon size={13} class="gicon" />{:else}<FolderIcon size={13} class="gicon" />{/if}
										<span class={g.kind === 'schema' ? 'mono gname' : 'gname'}><BreakableName text={g.name} /></span>
										<small>{g.total.toLocaleString()}</small>
									</div>
								</td>
								<td class="faint" colspan="2">{actionText(g)}</td>
							</tr>
						{:else}
							{@const n = r.node}
							<tr data-testid="work-plan-node" data-node={n.node} data-action={n.action} aria-level={r.depth + 1}>
								<td><div class="inner" style:padding-left="{indent(r.depth) + 22}px"><a href={nodeHref(n.node)} class="mono"><BreakableName text={nameOf(n.node)} /></a></div></td>
								<td>{plannedActionLabel[n.action] ?? n.action}</td>
								<td class="faint mono" title={n.origin ? undefined : `No relation in ${work?.command === 'clone' ? work.from : 'the origin'} is known for it yet`}><BreakableName text={n.origin ?? '—'} /> → <BreakableName text={n.destination ?? '—'} /></td>
							</tr>
						{/if}
					{/snippet}
				</DataTable>
			</div>
		{:else if nodes.length}
			<DataTable class="static compact" embedded wrapRows {columns} rows={nodes} key={(n) => n.node} rowHeight={32} empty="">
				{#snippet row(n)}
					<tr data-testid="work-plan-node" data-node={n.node} data-action={n.action}>
						<td><span class="mono"><BreakableName text={nameOf(n.node)} /></span></td>
						<td>{plannedActionLabel[n.action] ?? n.action}</td>
					</tr>
				{/snippet}
			</DataTable>
		{/if}
		{#if work.command === 'janitor' && work.kept.length}
			<div class="kept">
				<DataTable class="static compact" embedded wrapRows columns={keptColumns} rows={work.kept} key={(k) => k.name} rowHeight={32} empty="">
					{#snippet row(k)}
						<tr data-testid="work-plan-kept"><td class="mono"><BreakableName text={k.name} /></td><td class="faint"><BreakableName text={k.reason} /></td></tr>
					{/snippet}
				</DataTable>
			</div>
		{/if}
	{/if}
</div>

<style>
	.work-plan {
		overflow-wrap: anywhere;
		display: flex;
		flex-direction: column;
		gap: var(--space-6);
	}
	.summary {
		display: flex;
		align-items: center;
		gap: var(--space-4);
		min-height: 32px;
	}
	.note {
		padding: var(--space-9) 0;
	}
	.blocked {
		color: var(--sb-warning);
	}
	.kept {
		margin-top: var(--space-4);
	}
	.clone {
		display: flex;
		flex-direction: column;
	}
	.inner {
		display: flex;
		min-width: 0;
		align-items: center;
		gap: var(--space-3);
	}
	.inner a,
	.gname {
		min-width: 0;
	}
	.inner small {
		flex-shrink: 0;
		color: var(--sb-text-faint);
		font-size: var(--type-small);
	}
	.inner :global(.gicon) {
		flex-shrink: 0;
		color: var(--sb-text-faint);
	}
	.inner :global(.chev svg) {
		transition: transform 0.12s;
	}
	.inner :global(.chev.open svg) {
		transform: rotate(90deg);
	}
	.chev-space {
		width: 20px;
		flex-shrink: 0;
	}
	tr.group .gname {
		font-weight: 500;
	}
	@media (prefers-reduced-motion: reduce) {
		.inner :global(.chev svg) {
			transition: none;
		}
	}
</style>
