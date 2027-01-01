<script lang="ts" generics="C extends CheckRow">
	import BreakableName from '@sqlstack/ui-kit/breakable-name.svelte';
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import ShieldCheckIcon from '@lucide/svelte/icons/shield-check';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import RelativeTime from '@sqlstack/ui-kit/list/relative-time.svelte';
	import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';
	import type { Snippet } from 'svelte';
	import type { Resource } from '@sqlstack/ui-kit/list/resource';
	import { checkOutcomeLabel, checkOutcomeTone, checkValue, ignoredFailure, kindLabel, outcomeOf, type CheckRow } from './checks';

	/** The four attributes of an audit-style check, which `details` draws by default. */
	const AUDIT_COLUMNS: TableColumn[] = [
		{ id: 'node', label: 'Attached to', width: '17%', truncate: false },
		{ id: 'severity', label: 'Severity', width: '80px' },
		{ id: 'phase', label: 'Scope', width: '120px', truncate: false },
		{ id: 'mode', label: 'Result type', width: '110px', truncate: false }
	];

	let { checks, filtered, now, opensCheck, openRow, to, details, detailColumns = AUDIT_COLUMNS, results = true }: {
		checks: Resource<C[]>;
		filtered: C[];
		now: number;
		opensCheck: (id: string) => boolean;
		openRow: (event: MouseEvent, path: string) => void;
		to: (path: string) => string;
		/** One cell per detail column. */
		details: Snippet<[C]>;
		detailColumns?: TableColumn[];
		/** Show each check's violations or measured value; off for checks that only pass or fail. */
		results?: boolean;
	} = $props();
	const all = $derived(checks.data ?? []);
	const hasRecent = $derived(all.some((c) => c.recentOutcomes !== null));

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

<DataTable class="checks" rowHeight={52} wrapRows columns={tableColumns} rows={filtered} key={(c) => c.id} resource={checks} empty={all.length ? 'No checks match the filter.' : 'No checks yet.'}>
	{#snippet row(c)}
		{@const o = outcomeOf(c)}
		<tr onclick={(e) => opensCheck(c.id) && openRow(e, `/checks/${c.id}`)}>
			<td>
				<div class="cell-name">
					<ShieldCheckIcon size={15} strokeWidth={1.75} />
					<div class="min-w-0">
						<a href={opensCheck(c.id) ? to(`/checks/${c.id}`) : undefined} class="check-name" title={c.name}><BreakableName text={c.name} /></a>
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
