<script lang="ts">
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import RelativeTime from '@sqlstack/ui-kit/list/relative-time.svelte';
	import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';
	import { checkOutcomeLabel, checkOutcomeTone } from '../checks';
	import type { NodeCheck } from './types';

	// The checks on a node, those that never ran after those that did. Severity, Scope and Result type show only
	// when the product reports them for some check.
	let { checks, now, openRow }: { checks: NodeCheck[]; now: number; openRow: (event: MouseEvent, href: string) => void } = $props();
	const rows = $derived([...checks.filter((c) => c.outcome !== null), ...checks.filter((c) => c.outcome === null)]);
	const severity = $derived(checks.some((c) => c.severity !== null));
	const scope = $derived(checks.some((c) => c.scope !== null));
	const mode = $derived(checks.some((c) => c.mode !== null));
	const results = $derived(checks.some((c) => c.result !== ''));
	const columns = $derived<TableColumn[]>([
		{ id: 'check', label: 'Check', minWidth: 200 },
		{ id: 'outcome', label: 'Outcome', width: '150px' },
		...(severity ? [{ id: 'severity', label: 'Severity', width: '100px' }] : []),
		...(scope ? [{ id: 'phase', label: 'Scope', width: '150px' }] : []),
		...(mode ? [{ id: 'mode', label: 'Result type', width: '130px' }] : []),
		...(results ? [{ id: 'result', label: 'Result', width: '100px', align: 'right' as const }] : []),
		{ id: 'checked', label: 'Last checked', width: '130px' }
	]);
</script>

<DataTable embedded {columns} {rows} key={(c) => c.key} empty="No checks.">
	{#snippet row(c)}
		<tr onclick={(e) => c.href && openRow(e, c.href)} data-testid={c.outcome === null ? 'unchecked-audit' : undefined}>
			<td>{#if c.href}<a class="mono" href={c.href}>{c.name}</a>{:else}<span class="mono">{c.name}</span>{/if}{#if c.column}<div class="cell-desc">column {c.column}</div>{/if}</td>
			<td>{#if c.outcome}<StatusLabel tone={checkOutcomeTone[c.outcome]} label={checkOutcomeLabel[c.outcome]} />{:else}<StatusLabel tone="var(--sb-text-faint)" label="Not checked yet" muted />{/if}</td>
			{#if severity}<td class="muted capitalize">{c.severity ?? '—'}</td>{/if}
			{#if scope}<td class="muted" title={c.scope?.help}>{c.scope?.label ?? '—'}</td>{/if}
			{#if mode}<td class="muted" title={c.mode?.help}>{c.mode?.label ?? '—'}</td>{/if}
			{#if results}<td class="num" class:muted={!c.result}>{c.result || '—'}</td>{/if}
			<td>{#if c.checkedAt}<RelativeTime value={formatAgo(c.checkedAt, now)} exact={formatStamp(c.checkedAt)} />{:else}<span class="muted">Never</span>{/if}</td>
		</tr>
	{/snippet}
</DataTable>

<style>
	.mono {
		color: var(--foreground);
		font: 12px var(--font-mono);
	}
	.muted {
		color: var(--muted-foreground);
	}
	.capitalize {
		text-transform: capitalize;
	}
</style>
