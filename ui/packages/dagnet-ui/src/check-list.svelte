<script lang="ts" generics="C extends CheckRow">
	import BreakableName from '@sqlstack/ui-kit/breakable-name.svelte';
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import ShieldCheckIcon from '@lucide/svelte/icons/shield-check';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import RelativeTime from '@sqlstack/ui-kit/list/relative-time.svelte';
	import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';
	import { tick, type Snippet } from 'svelte';
	import type { Resource } from '@sqlstack/ui-kit/list/resource';
	import { checkOutcomeLabel, checkOutcomeTone, checkValue, ignoredFailure, kindLabel, outcomeOf, type CheckRow } from './checks';

	/** The four attributes of an audit-style check, which `details` draws by default. */
	const AUDIT_COLUMNS: TableColumn[] = [
		{ id: 'node', label: 'Attached to', width: '17%', truncate: false },
		{ id: 'severity', label: 'Severity', width: '80px' },
		{ id: 'phase', label: 'Scope', width: '120px', truncate: false },
		{ id: 'mode', label: 'Result type', width: '110px', truncate: false }
	];

	let { checks, filtered, now, opensCheck, openRow, to, details, detailColumns = AUDIT_COLUMNS, results = true, checkHref, panel }: {
		checks: Resource<C[]>;
		filtered: C[];
		now: number;
		opensCheck: (id: string) => boolean;
		openRow: (event: MouseEvent, path: string) => void;
		to: (path: string) => string;
		/** A product's check page, before the app base is added. */
		checkHref?: (check: C) => string;
		/** Open the check beside the list instead of navigating to a page. */
		panel?: Snippet<[C]>;
		/** One cell per detail column. */
		details: Snippet<[C]>;
		detailColumns?: TableColumn[];
		/** Show each check's violations or measured value; off for checks that only pass or fail. */
		results?: boolean;
	} = $props();
	const shield = $props.id();
	// A host that navigates to a separate page never needs the drawer or its stylesheet.
	let RunDrawer = $state.raw<typeof import('./run-drawers/run-drawer.svelte').default>();
	const all = $derived(checks.data ?? []);
	const hasRecent = $derived(all.some((c) => c.recentOutcomes !== null));
	let selected = $state<string | null>(null);
	const active = $derived(selected === null ? null : filtered.find((c) => c.id === selected && opensCheck(c.id)));
	let opener: HTMLElement | null = null;
	let heading = $state<HTMLElement>();
	let listWidth = $state<number>();
	async function show(check: C, button: HTMLElement) {
		opener = button;
		selected = check.id;
		const focused = document.activeElement;
		RunDrawer ??= (await import('./run-drawers/run-drawer.svelte')).default;
		await tick();
		if (selected === check.id && document.activeElement === focused) heading?.focus();
	}
	async function close() {
		selected = null;
		await tick();
		opener?.focus();
	}
	$effect(() => {
		if (selected !== null && (!active || !panel)) selected = null;
	});
	// Escape also cancels the selection before the drawer can install its own listener.
	$effect(() => {
		if (!active || RunDrawer) return;
		const cancel = (event: KeyboardEvent) => {
			if (event.key === 'Escape' && !event.defaultPrevented) selected = null;
		};
		window.addEventListener('keydown', cancel);
		return () => window.removeEventListener('keydown', cancel);
	});

	/** The latest outcomes the Recent column holds, newest on the right: 4 px each with 1 px between, in 68 px inside its padding. */
	const RECENT_SHOWN = 13;
	const tableColumns = $derived<TableColumn[]>([
		// Attached to takes a share and the check's name the rest; the short columns wrap to a second line rather
		// than cutting, so together the columns fit a 1,440 px window without scrolling sideways.
		{ id: 'check', label: 'Check', minWidth: 260, truncate: false },
		{ id: 'outcome', label: 'Outcome', width: '145px', truncate: false },
		...detailColumns,
		...(results ? [{ id: 'result', label: 'Result', width: '80px', align: 'right' as const }] : []),
		...(hasRecent ? [{ id: 'recent', label: 'Recent', width: '100px' }] : []),
		{ id: 'checked', label: 'Last checked', width: '110px' }
	]);
</script>

<svg class="absolute size-0" aria-hidden="true"><defs><ShieldCheckIcon id={shield} size={15} strokeWidth={1.75} /></defs></svg>
{#snippet table()}
<DataTable class="checks" rowHeight={52} wrapRows overscan={4} columns={tableColumns} rows={filtered} key={(c) => c.id} resource={checks} empty={all.length ? 'No checks match the filter.' : 'No checks yet.'}>
	{#snippet row(c)}
		{@const o = outcomeOf(c)}
		{@const enabled = opensCheck(c.id)}
		{@const path = enabled && !panel ? checkHref?.(c) ?? `/checks/${c.id}` : null}
		<tr onclick={(e) => {
			if (path) openRow(e, path);
			else if (enabled && panel && !(e.target as Element).closest('a, button, input, label, [data-control]')) {
				show(c, e.currentTarget.querySelector<HTMLButtonElement>('button.check-name')!);
			}
		}}>
			<td>
				<div class="cell-name">
					<svg width="15" height="15" aria-hidden="true"><use href="#{shield}" /></svg>
					<div class="min-w-0">
						{#if panel && enabled}
							<!-- raw-button: the check name opens the panel and must wrap like the row link, unlike a single-line action -->
							<button type="button" class="check-name text-left" title={c.name} aria-expanded={selected === c.id} onclick={(e) => show(c, e.currentTarget)}><BreakableName text={c.name} /></button>
						{:else}
							<!-- The 260px minimum leaves 200px for the name after the shield and padding. -->
							<a href={path ? to(path) : undefined} class="check-name" title={c.name}><BreakableName text={c.name} fits={25} /></a>
						{/if}
						<div class="cell-desc">{kindLabel(c)}</div>
					</div>
				</div>
			</td>
			<td>
				<StatusLabel tone={checkOutcomeTone[o]} label={checkOutcomeLabel[o]} />
				{#if ignoredFailure(c)}<span class="ignored" title="Its build let this failure through instead of stopping: audit failures don't stop that job">ignored</span>{/if}
			</td>
			{@render details(c)}
			{#if results}<td class="num" style:color={o === 'pass' ? 'var(--muted-foreground)' : checkOutcomeTone[o]}>{checkValue(c.latest, c.evaluationMode)}</td>{/if}
			{#if hasRecent}<td><span class="mini-strip">{#each (c.recentOutcomes ?? []).slice(-RECENT_SHOWN) as r, i (i)}<i style:background={checkOutcomeTone[r]}></i>{/each}</span></td>{/if}
			<td><RelativeTime value={formatAgo(c.latest?.evaluatedAt, now)} exact={formatStamp(c.latest?.evaluatedAt)} /></td>
		</tr>
	{/snippet}
</DataTable>
{/snippet}

{#if panel}
	<div class="flex min-h-0 min-w-0 flex-1">
		<div class="flex min-h-0 min-w-0 flex-1 flex-col" inert={!!active && listWidth === 0} bind:clientWidth={listWidth}>{@render table()}</div>
		{#if active && RunDrawer}
			<RunDrawer label={active.name} onclose={close}>
				{#snippet header()}<strong tabindex="-1" bind:this={heading}><BreakableName text={active.name} /></strong>{/snippet}
				{#key active.id}{@render panel(active)}{/key}
			</RunDrawer>
		{/if}
	</div>
{:else}
	{@render table()}
{/if}

<style>
	.check-name {
		display: block;
		color: var(--foreground);
		font: 12px var(--font-mono);
	}
	.check-name:hover {
		color: var(--primary);
	}
	.mini-strip {
		display: inline-flex;
		gap: 1px;
		height: 12px;
	}
	.mini-strip i {
		width: 4px;
		border-radius: 1px;
		opacity: 0.8;
	}
	.ignored {
		margin-left: 6px;
		padding: 0 6px;
		border-radius: 999px;
		background: color-mix(in srgb, var(--sb-warning) 14%, transparent);
		color: color-mix(in srgb, var(--sb-warning) 75%, var(--foreground));
		font-size: 11px;
	}
</style>
