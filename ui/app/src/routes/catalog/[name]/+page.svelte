<script lang="ts">
	import { page } from '$app/state';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { shortRunId } from '@sqlstack/dagnet-ui/run-id';
	import { nodeStatusLabel, nodeStatusTone, type RunNodeStatus } from '@sqlstack/dagnet-ui/node-status';
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import RelativeTime from '@sqlstack/ui-kit/list/relative-time.svelte';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import Loading from '@sqlstack/ui-kit/loading.svelte';
	import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';
	import { PRODUCT, openRow, to } from '$lib/app';
	import { outcomeLabel, outcomeTone, readNode, type CatalogNode } from '$lib/nodes';
	import { useNow } from '$lib/now.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';

	const key = $derived(page.params.name ?? '');
	const res = createResource((scope) => readNode(scope, key), ['runs', 'snapshot']);
	const now = useNow();
	const shown = $derived(res.data ?? null);
	const runs = $derived({ ...res, data: shown?.runs ?? null });
	const columns: TableColumn[] = [
		{ id: 'run', label: 'Run', width: '150px' },
		{ id: 'job', label: 'Job', minWidth: 160 },
		{ id: 'status', label: 'Outcome', width: '150px' },
		{ id: 'why', label: 'Why', width: '30%' },
		{ id: 'ended', label: 'Ended', width: '130px' }
	];
	const href = (k: string) => `/catalog/${encodeURIComponent(k)}`;
	const toneOf = (s: string) => nodeStatusTone[s as RunNodeStatus] ?? 'var(--sb-text-faint)';
	const labelOf = (s: string) => nodeStatusLabel[s as RunNodeStatus] ?? s;
</script>

{#snippet neighbours(title: string, list: CatalogNode[], none: string)}
	<div class="group">
		<h3>{title}</h3>
		{#each list as n (n.key)}
			<a class="neighbour" href={to(href(n.key))}><StatusLabel tone={outcomeTone[n.outcome]} label={n.name} muted={n.outcome === 'never'} /></a>
		{:else}
			<span class="muted">{none}</span>
		{/each}
	</div>
{/snippet}

<Topbar product={PRODUCT} title="Catalog" subject={shown?.node.name ?? key} />
<div class="flex min-h-0 flex-1 flex-col">
	<div class="head">
		<a href={to('/catalog')} class="back">← Catalog</a>
		<span class="name">{key}</span>
		{#if shown}
			<StatusLabel tone={outcomeTone[shown.node.outcome]} label={outcomeLabel[shown.node.outcome]} muted={shown.node.outcome === 'never'} />
			{#if shown.node.runId}<span class="muted">in run <a class="link" href={to(`/runs/${shown.node.runId}`)}><code>{shortRunId(shown.node.runId)}</code></a> <RelativeTime value={formatAgo(shown.node.endedAt ?? undefined, now.value)} exact={formatStamp(shown.node.endedAt ?? undefined)} /></span>{/if}
			<span class="tags">{#each shown.node.tags as t (t)}<code>{t}</code>{/each}</span>
		{/if}
	</div>
	{#if res.error}
		<div class="msg err">Couldn't load this: {res.error}</div>
	{:else if res.data === null}
		<div class="msg">No node <code>{key}</code> in {place.current?.name}'s current snapshot.</div>
	{:else if shown}
		{#if shown.error}
			<div class="error" data-testid="node-error">
				<b>{shown.error.code ?? 'Failed'}</b>{#if shown.error.path} · <code>{shown.error.path}</code>{/if}
				{#if shown.error.message}<pre>{shown.error.message}</pre>{/if}
			</div>
		{/if}
		<div class="graph">
			{@render neighbours('Reads', shown.upstream, 'Nothing: it reads no other node.')}
			{@render neighbours('Read by', shown.downstream, 'Nothing reads it.')}
		</div>
		<DataTable class="static" {columns} rows={shown.runs} key={(r) => r.runId} resource={runs} empty="No run has built this node yet.">
			{#snippet row(r)}
				<tr onclick={(e) => openRow(e, `/runs/${r.runId}`)}>
					<td><a class="link" href={to(`/runs/${r.runId}`)}><code>{shortRunId(r.runId)}</code></a></td>
					<td>{#if r.jobKey}<a class="link" href={to(`/jobs/${encodeURIComponent(r.jobKey)}`)}>{r.jobKey}</a>{:else}<span class="muted">ad hoc</span>{/if}</td>
					<td><StatusLabel tone={toneOf(r.status)} label={labelOf(r.status)} /></td>
					<td class="muted">{#if r.errorCode}<code>{r.errorCode}</code>{:else if r.skippedBecauseOf}skipped because of <a class="link" href={to(href(r.skippedBecauseOf))}>{r.skippedBecauseOf}</a>{/if}</td>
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
		flex-wrap: wrap;
		align-items: center;
		gap: 12px;
		padding: 12px 24px;
		border-bottom: 1px solid var(--border);
		font-size: 12.5px;
	}
	.back,
	.muted {
		color: var(--muted-foreground);
	}
	.name {
		font: 600 13px var(--font-mono);
	}
	.link {
		color: var(--primary);
	}
	.tags {
		display: inline-flex;
		gap: 6px;
		font-size: 12px;
	}
	.graph {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 24px;
		padding: 16px 24px;
		border-bottom: 1px solid var(--border);
		font-size: 12.5px;
	}
	.group {
		display: flex;
		flex-wrap: wrap;
		gap: 8px 14px;
		align-items: baseline;
	}
	.group h3 {
		width: 100%;
		font-weight: 600;
		font-size: 12.5px;
	}
	.neighbour {
		font-family: var(--font-mono);
	}
	.error {
		margin: 16px 24px 0;
		padding: 10px 12px;
		border: 1px solid var(--sb-error);
		border-radius: var(--radius);
		font-size: 12.5px;
	}
	.error pre {
		margin: 8px 0 0;
		white-space: pre-wrap;
		font-size: 12px;
	}
	.msg {
		padding: 24px;
		font-size: 13px;
	}
	.err {
		color: var(--sb-error);
	}
</style>
