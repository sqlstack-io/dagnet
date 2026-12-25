<script lang="ts" generics="R extends NodeRun">
	import type { Snippet } from 'svelte';
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import RelativeTime from '@sqlstack/ui-kit/list/relative-time.svelte';
	import { formatAgo, formatMs, formatStamp } from '@sqlstack/ui-kit/time';
	import type { NodeRun } from './types';

	// A node's builds, newest first. A product adds a column of its own, such as SQLBuild's estimated cost, with
	// `extra`, and draws something above the table, such as a cost chart, with `header`.
	let {
		runs,
		now,
		jobHref,
		header,
		extra
	}: {
		runs: R[];
		now: number;
		jobHref: (key: string) => string;
		header?: Snippet;
		extra?: { column: TableColumn; cell: Snippet<[R]> };
	} = $props();
	const showRows = $derived(runs.some((r) => r.rows !== null));
	const showDuration = $derived(runs.some((r) => r.durationMs !== null));
	const columns = $derived<TableColumn[]>([
		{ id: 'outcome', label: 'Outcome', minWidth: 200, truncate: false },
		{ id: 'run', label: 'Run', width: '24%' },
		{ id: 'job', label: 'Job', width: '16%' },
		...(showRows ? [{ id: 'rows', label: 'Rows', width: '90px', align: 'right' as const }] : []),
		...(showDuration ? [{ id: 'duration', label: 'Duration', width: '90px', align: 'right' as const }] : []),
		...(extra ? [extra.column] : []),
		{ id: 'started', label: 'Started', width: '120px' }
	]);
</script>

{@render header?.()}

<DataTable class="static" embedded {columns} rows={runs} key={(r) => r.key} empty="No builds yet.">
	{#snippet row(r)}
		<tr>
			<td>
				<StatusLabel tone={r.status.tone} label={r.status.label} />
				{#if r.message}<div class="detail" class:failed={r.failed}>{r.message}</div>{/if}
			</td>
			<td>
				{#if r.run}<a class="mono link" href={r.run.href}>{r.run.label}</a>
				{:else if r.noRun}<span class="muted" title={r.noRun.help}>{r.noRun.label}</span>
				{:else}<span class="muted">—</span>{/if}
			</td>
			<td>{#if r.jobKey}<a class="link" href={jobHref(r.jobKey)}>{r.jobKey}</a>{:else}<span class="muted">{r.run ? 'Manual' : '—'}</span>{/if}</td>
			{#if showRows}<td class="num muted">{r.rows === null ? '—' : r.rows.toLocaleString('en-US')}</td>{/if}
			{#if showDuration}<td class="num muted">{formatMs(r.durationMs)}</td>{/if}
			{#if extra}{@render extra.cell(r)}{/if}
			<td><RelativeTime value={formatAgo(r.startedAt ?? undefined, now)} exact={formatStamp(r.startedAt ?? undefined)} /></td>
		</tr>
	{/snippet}
</DataTable>

<style>
	.mono {
		font: 12px var(--font-mono);
	}
	.link {
		color: var(--primary);
	}
	.muted {
		color: var(--muted-foreground);
	}
	.detail {
		margin-top: 3px;
		color: var(--muted-foreground);
		font-size: 12px;
	}
	.detail.failed {
		color: var(--sb-error);
	}
</style>
