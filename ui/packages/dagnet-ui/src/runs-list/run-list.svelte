<script lang="ts">
	import BreakableName from '@sqlstack/ui-kit/breakable-name.svelte';
	import DisclosureButton from '@sqlstack/ui-kit/disclosure-button.svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import Loading from '@sqlstack/ui-kit/loading.svelte';
	import CalendarClockIcon from '@lucide/svelte/icons/calendar-clock';
	import RadarIcon from '@lucide/svelte/icons/radar';
	import UserIcon from '@lucide/svelte/icons/user';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import { shortRunId } from '@sqlstack/dagnet-ui/run-id';
	import { runStatusTone } from '@sqlstack/dagnet-ui/run-status';
	import CopyButton from '../copy-button.svelte';
	import { runKindLabel, selectionSummary } from '../run-labels';
	import RunStatusPill from '../run-status-pill.svelte';
	import type { RunRow } from '../runs';
	import { formatAgo, formatDuration, formatStamp } from '@sqlstack/ui-kit/time';
	import type { RunsState } from './state.svelte';
	import type { TokenKey } from './types';
	import { addToken, statusLine } from './index';

	let { list, noRuns }: { list: RunsState; noRuns: string } = $props();
	const p = $derived(list.params);
	const filtered = $derived(p.q.trim() !== '' || p.range !== 'any');
	const emptyText = $derived.by(() => {
		if (filtered) return 'No runs match these filters. Clear a filter or widen the date range.';
		if (p.tab === 'active') return 'Nothing is running or waiting right now.';
		if (p.tab === 'queued') return 'Nothing queued.';
		if (p.tab === 'failed') return 'No failed runs.';
		if (p.tab === 'cancelled') return 'No cancelled runs.';
		return noRuns;
	});

	function onfilter(key: TokenKey, value: string) {
		list.update({ q: addToken(p.q, key, value), view: 'list' });
	}

	const host = $derived(list.host);
	const OVERSCAN = 8;
	const rows = $derived(list.display);
	let last = $state(0);
	const runColumns: TableColumn[] = [
		{ id: 'sel', label: '', width: '40px', class: 'sel' },
		{ id: 'run', label: 'Run', width: '140px' },
		{ id: 'what', label: 'What', minWidth: 200, truncate: false },
		{ id: 'by', label: 'Started by', width: '220px', truncate: false },
		{ id: 'status', label: 'Status', width: '280px' },
		{ id: 'started', label: 'Started', width: '150px' },
		{ id: 'took', label: 'Took', width: '90px', align: 'right' }
	];

	// Fetch the next cursor page when the window nears the end.
	$effect(() => {
		if (list.hasMore && !list.loadingMore && !list.loading && last >= rows.length - OVERSCAN) void list.loadMore();
	});

	const toneColor = { muted: 'var(--muted-foreground)', warn: 'var(--sb-warning)', error: 'var(--sb-error)', live: 'var(--sb-running)' };
	const kindToken = (r: RunRow) => (r.run.kind === 'adhoc' ? 'adhoc' : r.run.kind);
	// What an ad-hoc command ran: its selectors, else whatever followed the verb (`--changed`, `--exclude …`).
	/** An ad-hoc run's selectors, or how many when they are many; the row's tooltip has the whole command. */
	const adhocWhat = (command: string[]) => {
		const select = host.commandSelection(command);
		if (select.length === 1) return select[0];
		return select.length ? selectionSummary(select, 'selector').text : command.slice(1).join(' ') || 'whole project';
	};
</script>

{#snippet chip(key: TokenKey, value: string, label: string, title: string)}
	<!-- raw-button: a value chip in a run row; clicking it filters the list by that value -->
	<button type="button" class="chip" onclick={() => onfilter(key, value)} {title}><BreakableName text={label} /></button>
{/snippet}

<DataTable phone={{ sel: 'select', run: 'title', status: 'status', what: 'wide' }} class="runs" rowHeight={52} wrapRows columns={runColumns} rows={rows} key={(d) => d.key} windowAbove={0} onwindow={(r) => (last = r.last)} empty={emptyText}>
	{#snippet head(c)}
		{#if c.id === 'sel'}
			<input type="checkbox" class="sb-check" checked={list.allVisibleSelected} indeterminate={list.selected.size > 0 && !list.allVisibleSelected} onchange={() => list.toggleAll()} aria-label="Select all loaded runs" />
		{/if}
	{/snippet}
	{#snippet row(d)}
				{@const r = d.row.run}
				{@const line = statusLine(d.row, host.now)}
				<tr class:child={d.child} class:checked={list.selected.has(r.id)} onclick={(e) => host.openRow(e, `/runs/${r.id}`)} onauxclick={(e) => e.button === 1 && host.openRow(e, `/runs/${r.id}`)}>
					<td class="sel">
						<i class="stripe" style:background={host.caveatOf?.(r) ? 'var(--sb-warning)' : runStatusTone[r.status]}></i>
						<input type="checkbox" class="sb-check" checked={list.selected.has(r.id)} onchange={() => list.toggleSelected(r.id)} aria-label="Select run {shortRunId(r.id)}" />
					</td>
					<td>
						<div class="run-id">
							<a class="mono" href={host.to(`/runs/${r.id}`)} title={r.id}>{shortRunId(r.id)}</a>
							<CopyButton value={r.id} label="Copy run ID" />
							{#if r.childRunCount && !d.child && !list.params.children}
								<DisclosureButton open={list.expanded.has(r.id)} onclick={() => list.toggleExpanded(r.id)} title="{list.expanded.has(r.id) ? 'Hide' : 'Show'} the {r.childRunCount} job runs in this group" class="ml-0.5 gap-0.5 text-[11.5px]">{r.childRunCount}</DisclosureButton>
							{/if}
						</div>
						{#if d.child || (list.params.children && r.parentRunId)}
							<div class="cell-desc">in job group <a href={host.to(`/runs/${r.parentRunId}`)}>{shortRunId(r.parentRunId ?? '')}</a></div>
						{/if}
					</td>
					<td class="what">
						<div class="line">
							{#if r.jobKey}
								{@render chip('job', r.jobKey, r.jobKey, `Show only runs of ${r.jobKey}`)}
								{#if r.narrowing}{@const tag = host.narrowingTag(r.narrowing, r.jobKey)}<span class="part" title={tag.title}>{tag.text}</span>{/if}{#if r.window}<span class="part" title="Processed the cursor range {r.window.start} → {r.window.end}">window</span>{/if}
							{:else}
								{#if r.adhocJobs.length}<span class="adhoc" title="Runs {r.adhocJobs.join(', ')} as one job group{r.command ? `: ${host.cli} ${r.command.join(' ')}` : ''}">ad hoc · <BreakableName text={r.adhocJobs.join(' + ')} /></span>{:else}<span class="adhoc" title={r.command ? `${host.cli} ${r.command.join(' ')}` : undefined}>ad hoc{#if r.command}: <code><BreakableName text={adhocWhat(r.command)} /></code>{/if}</span>{/if}
							{/if}
							{#if r.snapshotName && r.snapshotName !== 'default'}
								{@render chip('snapshot', r.snapshotName, r.snapshotName, `Show only runs on ${r.snapshotName}`)}
							{/if}
							{@render chip('kind', kindToken(d.row), runKindLabel[r.kind].toLowerCase(), `Show only ${runKindLabel[r.kind].toLowerCase()} runs`)}
						</div>
					</td>
					<td class="by">
						<div class="line">
							{#if r.origin === 'schedule' && r.triggerName}
								<CalendarClockIcon size={13} />
								{@render chip('schedule', r.triggerName, r.triggerName, `Show only runs started by the ${r.triggerName} schedule`)}
								<a class="go" href={host.to(`/triggers/${r.triggerId}`)} title="Open the schedule">↗</a>
							{:else if r.origin === 'sensor' && r.triggerName}
								<RadarIcon size={13} />
								{@render chip('sensor', r.triggerName, r.triggerName, `Show only runs started by the ${r.triggerName} sensor`)}
								<a class="go" href={host.to(`/triggers/${r.triggerId}`)} title="Open the sensor">↗</a>
							{:else}
								<UserIcon size={13} />
								{@render chip('by', r.requestedBy.name, r.requestedBy.displayName, `Show only runs started by ${r.requestedBy.displayName} (${r.requestedBy.name})`)}
							{/if}
						</div>
						{#if r.rerunOfRunId}
							<div class="cell-desc">Rerun of <a href={host.to(`/runs/${r.rerunOfRunId}`)}>{shortRunId(r.rerunOfRunId)}</a></div>
						{:else if r.origin === 'schedule' && r.tickScheduledFor}
							<div class="cell-desc" title="Scheduled time of the tick that requested it">due {formatStamp(r.tickScheduledFor).slice(11)}</div>
						{/if}
					</td>
					<td>
						<RunStatusPill status={r.status} caveat={host.caveatOf?.(r) ?? null} />
						{#if r.skippedVersions.length}{@const s = r.skippedVersions.at(-1)!}<span class="skip-mark" title="v{s.generation} not used · {s.message}" data-testid="skipped-mark"><TriangleAlertIcon size={12} /></span>{/if}
						<div class="status-line" style:color={toneColor[line.tone]} title={line.title ?? line.text}>{line.text}</div>
					</td>
					<td>
						{#if r.startedAt}
							<time class="muted" title={formatStamp(r.startedAt)}>{formatAgo(r.startedAt, host.now)}</time>
						{:else}
							<time class="muted" title="Queued {formatStamp(r.queuedAt)}">queued {formatAgo(r.queuedAt, host.now)}</time>
						{/if}
					</td>
					<td class="num">
						<span class:live={!r.endedAt && !!r.startedAt} class="muted took">{r.startedAt ? formatDuration(r.startedAt, r.endedAt, host.now) : '—'}</span>
					</td>
				</tr>
	{/snippet}
	{#snippet emptyRow()}
		<tr class="load-row">
			<td colspan={runColumns.length} class="empty">
				{#if list.error}
					<span class="err">Couldn't load runs: {list.error}</span> <Button variant="link" size="inline" onclick={() => list.refresh()}>Retry</Button>
				{:else if list.resetting}
					<Loading lines={4} />
				{:else}
					{emptyText}
				{/if}
			</td>
		</tr>
	{/snippet}
	{#snippet after()}
		{#if list.loadingMore || list.hasMore}
			<tr class="load-row"><td colspan={runColumns.length} class="empty">Loading more…</td></tr>
		{:else if rows.length > 20}
			<tr class="load-row"><td colspan={runColumns.length} class="empty">That's all {rows.length} runs.</td></tr>
		{/if}
	{/snippet}
</DataTable>

<style>
	/* A group run whose jobs passed over a newer version. */
	.skip-mark {
		display: inline-flex;
		margin-left: 6px;
		vertical-align: middle;
		color: var(--sb-warning);
	}
	tr.checked td {
		background: color-mix(in srgb, var(--primary) 7%, transparent);
	}
	:global(.runs .sel) {
		position: relative;
		padding-right: 4px !important;
		padding-left: 14px !important;
		text-align: center;
	}
	.stripe {
		position: absolute;
		top: 6px;
		bottom: 6px;
		left: 0;
		width: 3px;
		border-radius: var(--radius);
	}
	@media (max-width: 640px) {
		.stripe { left: -12px; top: 0; bottom: 0; }
		td .status-line { white-space: normal; overflow-wrap: anywhere; }
	}
	.run-id {
		display: flex;
		align-items: center;
		gap: 4px;
	}
	.mono,
	code {
		font-family: var(--font-mono);
		font-size: 12px;
	}
	.run-id a:hover,
	.cell-desc a:hover {
		color: var(--primary);
		text-decoration: underline;
	}
	tr.child td:nth-child(2) {
		padding-left: 28px;
	}
	tr.child {
		background: color-mix(in srgb, var(--sb-hover) 45%, transparent);
	}
	.line {
		display: flex;
		min-width: 0;
		align-items: center;
		gap: 6px;
		color: var(--muted-foreground);
	}
	.what .line {
		flex-wrap: wrap;
	}
	.by :global(svg) {
		flex-shrink: 0;
	}
	.chip {
		min-width: 0;
		overflow-wrap: anywhere;
		text-align: left;
		max-width: 100%;
		padding: 0 7px;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		color: var(--foreground);
		font-size: 12px;
		line-height: 18px;
	}
	.chip:hover {
		border-color: color-mix(in srgb, var(--primary) 50%, var(--border));
		background: var(--sb-hover);
	}
	.what .chip + .chip {
		color: var(--muted-foreground);
		font-size: 11.5px;
	}
	.part {
		color: var(--muted-foreground);
		font-size: 11.5px;
	}
	.adhoc {
		min-width: 0;
		color: var(--muted-foreground);
	}
	.go {
		color: var(--sb-text-faint);
		font-size: 12px;
	}
	.go:hover {
		color: var(--primary);
	}
	.status-line {
		overflow: hidden;
		margin-top: 2px;
		font-size: 12px;
		text-overflow: ellipsis;
	}
	.muted {
		color: var(--muted-foreground);
		font-size: 12.5px;
	}
	.took {
		font-variant-numeric: tabular-nums;
	}
	.took.live {
		color: var(--sb-running);
	}
	.empty {
		padding: 28px;
		color: var(--muted-foreground);
		text-align: center;
	}
	.err {
		color: var(--sb-error);
	}
</style>
