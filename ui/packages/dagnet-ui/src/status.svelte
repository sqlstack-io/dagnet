<script lang="ts">
	import HealthTable from './health-table.svelte';
	import Loading from '@sqlstack/ui-kit/loading.svelte';
	import { formatMs, formatStamp } from '@sqlstack/ui-kit/time';
	import type { HealthView } from './health';

	let { health, now, faults }: { health: HealthView; now: number; faults?: ReadonlyMap<string, Set<string>> } = $props();

	const report = $derived(health.report);
	const components = $derived(report?.components.map(part => {
		const reasons = part.component === 'location' && part.locationId && faults?.get(part.locationId);
		if (!reasons) return part;
		return {
			...part,
			status: part.status === 'healthy' ? 'degraded' as const : part.status,
			since: part.status === 'healthy' ? null : part.since,
			reason: [part.reason, ...reasons].filter(Boolean).join(' · ')
		};
	}));
	const budget = $derived(health.details?.find((part) => part.component === 'control_database')?.writerBudget);
</script>

<!-- Public: the shell shows it without a session, and monitoring can read the same /api/health. -->
<div class="status" data-testid="status-page">
	{#if health.unreachable}
		<p class="reason" data-testid="status-reason">{health.unreachable.reason}</p>
	{/if}
	{#if report && components}
		<p class="muted">Checked {formatStamp(report.checkedAt)} · {#if faults?.size}includes signed-in calendar information.{:else}the server reports this at <code>/api/health</code>, without signing in.{/if}</p>
		<HealthTable {now} report={{...report, components}} details={health.details} />
		{#if budget}
			<section aria-label="Control writer">
				<h2>Control writer</h2>
				<dl>
					<div><dt>Scheduler lease age</dt><dd>{formatMs(report.leaseAgeMs)}</dd></div>
					<div>
						<dt>Longest hold (past hour)</dt>
						<dd>{formatMs(budget.longestMs)}{budget.operation ? ` · ${budget.operation}` : ''}</dd>
						{#if budget.endedAt}<dd class="muted">Ended {formatStamp(budget.endedAt)}</dd>{/if}
					</div>
					<div><dt>Over budget today (UTC)</dt><dd>{budget.overToday}</dd><dd class="muted">More than 2s or 50 statements</dd></div>
				</dl>
			</section>
		{/if}
	{:else if !health.unreachable}
		<div class="w-60"><Loading /></div>
	{/if}
</div>

<style>
	.status {
		max-width: 1040px;
		overflow: auto;
		padding: 20px;
	}
	section {
		margin-top: 24px;
		font-size: 13px;
	}
	h2, dd { font-weight: 600; }
	dl {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
		gap: 16px;
		margin-top: 12px;
	}
	dt { color: var(--muted-foreground); }
	dd { margin-top: 4px; overflow-wrap: anywhere; }
	dd.muted { font-weight: 400; }
	.muted {
		margin-bottom: 12px;
		color: var(--muted-foreground);
		font-size: 12.5px;
	}
	.reason {
		margin-bottom: 12px;
		font-size: 13.5px;
	}
</style>
