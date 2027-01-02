<script lang="ts">
	import type { HealthComponent, HealthComponentDetails, HealthStatus, ServerHealth } from './types';
	import { formatAgo, formatClock, formatStamp } from '@sqlstack/ui-kit/time';
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';

	// The table accepts product-specific parts without widening the server's wire format.
	type Part = Pick<HealthComponent, 'name' | 'locationId' | 'status' | 'since' | 'reason' | 'lastSuccess'> & { component: string };
	type Report = { server: Pick<ServerHealth['server'], 'version' | 'startedAt'>; components: Part[] };
	type Detail = Omit<HealthComponentDetails, 'component'> & { component: string };
	/** `details` are administrators' only: where the database is, each cause, and the requests that failed. */
	let { now, report, details = null }: { now: number; report: Report; details?: Detail[] | null } = $props();

	const tone: Record<HealthStatus, string> = { healthy: 'var(--sb-success)', degraded: 'var(--sb-warning)', unavailable: 'var(--sb-error)' };
	const label: Record<HealthStatus, string> = { healthy: 'Healthy', degraded: 'Degraded', unavailable: 'Unavailable' };
	const detailOf = (component: string, locationId: string | null) => details?.find((d) => d.component === component && d.locationId === locationId) ?? null;
	const columns: TableColumn[] = [
		{ id: 'part', label: 'Part', width: '20%' },
		{ id: 'state', label: 'State', width: '120px' },
		{ id: 'since', label: 'Since', width: '210px', truncate: false },
		{ id: 'reason', label: 'Reason', truncate: false },
		{ id: 'worked', label: 'Last worked', width: '120px' }
	];
</script>

<div class="health" data-testid="health-table">
	<DataTable class="static" embedded {columns} rows={report.components} key={(part) => `${part.component}:${part.locationId ?? ''}`} empty="No parts reported.">
		{#snippet row(part)}
			{@const detail = detailOf(part.component, part.locationId)}
			{@const showDetail = detail && (detail.host || detail.writerHold || detail.errorChain.length || detail.requestIds.length)}
			<tr data-component={part.component}>
				<td>
					{part.name}
					{#if part.component === 'server'}<span class="faint">v{report.server.version}</span>{/if}
				</td>
				<td><span class="state"><i style:background={tone[part.status]}></i>{label[part.status]}</span></td>
				<td class="since" title={formatStamp(part.since)}>{#if part.since}<span class="stamp"><span>{formatClock(part.since, now)}</span> <span class="age">{formatAgo(part.since, now)}</span></span>{:else}—{/if}</td>
				<td class="reason" class:no-reason={!part.reason && !showDetail}>
					{part.reason ?? (showDetail ? '' : '—')}
					{#if detail && showDetail}
						<div class="detail" data-testid="health-detail">
							{#if detail.host}<div>Host <code>{detail.host}</code></div>{/if}
							{#if detail.writerHold}<div data-testid="writer-hold">Writing now: {detail.writerHold}</div>{/if}
							{#each detail.errorChain as cause, i (i)}<div><code>{cause}</code></div>{/each}
							{#if detail.requestIds.length}<div>Requests {#each detail.requestIds as id (id)}<code>{id}</code> {/each}</div>{/if}
						</div>
					{/if}
				</td>
				<td class="worked" title={formatStamp(part.lastSuccess)}>{part.component === 'server' ? `up ${formatAgo(report.server.startedAt, now).replace(/ ago$/, '')}` : part.lastSuccess ? formatAgo(part.lastSuccess, now) : 'Not yet'}</td>
			</tr>
		{/snippet}
	</DataTable>
</div>

<style>
	.health {
		container-type: inline-size;
		font-size: 13px;
	}
	/* The separator lives in the gap. When the age starts a line it falls outside the stamp. */
	.stamp { --gap: 10px; display: inline-flex; flex-wrap: wrap; column-gap: var(--gap); overflow: clip; vertical-align: top; }
	.age { position: relative; white-space: nowrap; }
	.age::before { content: '·'; position: absolute; inset-inline-start: calc(-1 * var(--gap)); width: var(--gap); text-align: center; }
	/* A sidebar can leave less than the five columns need even on a tablet. */
	@container (max-width: 720px) {
		.health :global(table) { display: block; min-width: 0 !important; }
		.health :global(colgroup) { display: none; }
		.health :global(thead) { position: absolute; clip-path: inset(50%); width: 1px; overflow: hidden; }
		.health :global(tbody) { display: block; }
		.health tr { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 4px 12px; padding: 10px 0; border-bottom: 1px solid var(--border); }
		.health tr td { padding: 0; border: none; white-space: normal; overflow-wrap: anywhere; }
		.health td:first-child { font-weight: 500; }
		.no-reason { display: none; }
		.health .reason { grid-column: 1 / -1; grid-row: 2; max-width: none; }
		.health .since, .health .worked { grid-column: 1 / -1; color: var(--muted-foreground); font-size: 12px; }
		.since::before { content: 'Since '; }
		tr:not([data-component='server']) .worked::before { content: 'Last worked: '; }
		tr[data-component='server'] .worked::first-letter { text-transform: uppercase; }
	}
	.state {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		white-space: nowrap;
	}
	.state i {
		display: inline-block;
		width: 8px;
		height: 8px;
		border-radius: 50%;
	}
	.reason {
		max-width: 46ch;
		overflow-wrap: anywhere;
	}
	.detail {
		margin-top: 4px;
		color: var(--muted-foreground);
		font-size: 12px;
	}
	.faint {
		margin-left: 6px;
		color: var(--sb-text-faint);
		font-size: 12px;
	}
</style>
