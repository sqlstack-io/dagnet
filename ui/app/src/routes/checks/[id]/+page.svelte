<script lang="ts">
	import { page } from '$app/state';
	import OutcomeStrip from '@sqlstack/dagnet-ui/outcome-strip.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { checkOutcomeLabel, checkOutcomeTone } from '@sqlstack/dagnet-ui/checks';
	import { shortRunId } from '@sqlstack/dagnet-ui/run-id';
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import RelativeTime from '@sqlstack/ui-kit/list/relative-time.svelte';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import Loading from '@sqlstack/ui-kit/loading.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import { plural } from '@sqlstack/ui-kit/counts';
	import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';
	import { PRODUCT, openRow, to } from '$lib/app';
	import { bareName, readCheck } from '$lib/checks';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { useNow } from '$lib/now.svelte';

	const id = $derived(page.params.id ?? '');
	const res = createResource((scope) => readCheck(scope, id), ['checks', 'runs', 'snapshot']);
	const now = useNow();
	const shown = $derived(res.data ?? null);
	const results = $derived({ ...res, data: shown?.results ?? null });
	const latest = $derived(shown?.results[0] ?? null);
	const columns: TableColumn[] = [
		{ id: 'run', label: 'Run', width: '170px' },
		{ id: 'outcome', label: 'Outcome', width: '145px' },
		{ id: 'ended', label: 'Checked', minWidth: 140 }
	];
</script>

<Topbar product={PRODUCT} title={`${bareName(id)} · Check`} />
<div class="flex min-h-0 flex-1 flex-col">
	<div class="head">
		<a href={to('/checks')} class="back">← Checks</a>
		<span class="name">{bareName(id)}</span>
		{#if shown}
			<span class="faint">Checks {#each shown.check.checks as name, i (name)}{i ? ', ' : ''}<code>{name}</code>{/each}</span>
			{#if latest}<StatusLabel tone={checkOutcomeTone[latest.outcome]} label={checkOutcomeLabel[latest.outcome]} />{/if}
		{/if}
	</div>
	{#if res.error}
		<div class="msg err">Couldn't load this: {res.error}</div>
	{:else if res.data === null}
		<div class="msg">No check <code>{id}</code> in {place.current?.name}.</div>
	{:else if shown}
		{#if shown.results.length}
			<div class="strip">
				<OutcomeStrip outcomes={shown.results.map((r) => r.outcome).reverse()} tones={checkOutcomeTone} caption={`last ${plural(shown.results.length, 'result')}`} />
			</div>
		{/if}
		<DataTable class="static" {columns} rows={shown.results} key={(r) => r.runId} resource={results} empty="This check hasn't run yet.">
			{#snippet row(r)}
				<tr onclick={(e) => openRow(e, `/runs/${r.runId}`)}>
					<td><a class="link" href={to(`/runs/${r.runId}`)}><code>{shortRunId(r.runId)}</code></a></td>
					<td><StatusLabel tone={checkOutcomeTone[r.outcome]} label={checkOutcomeLabel[r.outcome]} /></td>
					<td><RelativeTime value={formatAgo(r.endedAt ?? undefined, now.value)} exact={formatStamp(r.endedAt ?? undefined)} /></td>
				</tr>
			{/snippet}
		</DataTable>
	{:else}
		<div class="msg"><Loading /></div>
	{/if}
</div>

<style>
	.head {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 12px 24px;
		border-bottom: 1px solid var(--border);
		font-size: 12.5px;
	}
	.back,
	.faint {
		color: var(--muted-foreground);
	}
	.name {
		font: 600 13px var(--font-mono);
	}
	.strip {
		padding: 16px 24px 8px;
		max-width: 480px;
	}
	.msg {
		padding: 24px;
		font-size: 13px;
	}
	.err {
		color: var(--sb-error);
	}
</style>
