<script lang="ts">
	import { page } from '$app/state';
	import { nodeStatusLabel, nodeStatusTone, type RunNodeStatus } from '@sqlstack/dagnet-ui/node-status';
	import { nodeLabel, runKindOriginLabel } from '@sqlstack/dagnet-ui/run-labels';
	import RunStatusPill from '@sqlstack/dagnet-ui/run-status-pill.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { formatAgo, formatDuration, formatStamp } from '@sqlstack/ui-kit/time';
	import { PRODUCT, to } from '$lib/app';
	import { person } from '$lib/person.svelte';
	import { readRun, watchChanges } from '$lib/runs';

	// A run's status, facts and nodes, each node linking to its output. The shared run page, with its tree, log and
	// panels, replaces this once its glue moves into @sqlstack/dagnet-ui.
	const runId = $derived(page.params.id ?? '');
	const place = $derived(person.bootstrap?.access.locations[0] ?? null);
	const scope = $derived(place ? { locationId: place.location_id, target: place.target } : null);

	let now = $state(Date.now());
	$effect(() => {
		const tick = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(tick);
	});

	let found = $state<Awaited<ReturnType<typeof readRun>> | undefined>(undefined);
	let error = $state<string | null>(null);
	$effect(() => {
		const s = scope;
		const id = runId;
		if (!s) return;
		let gone = false;
		// Reads overlap when changes come quickly: only the newest one started may show its answer.
		let asked = 0;
		const load = () => {
			const ask = ++asked;
			const current = () => !gone && ask === asked;
			return readRun(s, id).then(
				(r) => current() && ((found = r), (error = null)),
				(e) => current() && (error = e instanceof Error ? e.message : String(e))
			);
		};
		void load();
		const stop = watchChanges(s, () => void load());
		return () => {
			gone = true;
			stop();
		};
	});
	const run = $derived(found?.run ?? null);
	const short = $derived(runId.slice(0, 8));
</script>

<Topbar product={PRODUCT} title="Runs" subject={`Run ${short}${run?.jobKey ? ` · ${run.jobKey}` : ''}`} />

<div class="run-page">
	<nav class="crumbs"><a href={to('/runs')}>Runs</a><span>/</span><span class="mono">{short}</span></nav>
	{#if person.bootstrap && !place}
		<p class="empty">You can't view any location's runs on this server.</p>
	{:else if error}
		<p class="empty" role="alert">Couldn't read this run: {error}</p>
	{:else if found === null}
		<p class="empty">No run {runId} in this location.</p>
	{:else if run && found}
		<header>
			<h1>{run.jobKey ?? 'Ad hoc run'}</h1>
			<RunStatusPill status={run.status} size="md" />
		</header>
		<dl class="facts">
			<dt>Started by</dt><dd>{runKindOriginLabel(run)}{run.triggerName ? ` · ${run.triggerName}` : ''}</dd>
			<dt>Queued</dt><dd title={formatStamp(run.queuedAt)}>{formatAgo(run.queuedAt, now)}</dd>
			<dt>Duration</dt><dd>{run.startedAt ? formatDuration(run.startedAt, run.endedAt, now) : 'not started'}</dd>
			{#if run.statusReason}<dt>Reason</dt><dd>{run.statusReason}</dd>{/if}
			<dt>Output</dt><dd><a href={to(`/runs/${runId}/output/run`)}>Lines printed outside any node</a></dd>
		</dl>
		<table class="sb-list">
			<thead><tr><th>Node</th>{#if found.children.length}<th>Job run</th>{/if}<th>Status</th><th>Duration</th><th></th></tr></thead>
			<tbody>
				{#each found.nodes as n (`${n.runId}/${n.node_key}`)}
					{@const status = n.status as RunNodeStatus}
					<tr>
						<td class="mono">{nodeLabel(n.node_key)}</td>
						{#if found.children.length}<td class="mono">{n.runId === runId ? '' : n.runId.slice(0, 8)}</td>{/if}
						<td><span class="sb-status" style:--tone={nodeStatusTone[status]}><span></span>{nodeStatusLabel[status] ?? n.status}</span>{#if n.error_code}<span class="code"> {n.error_code}</span>{/if}</td>
						<td>{n.started_at ? formatDuration(n.started_at, n.ended_at, now) : ''}</td>
						<td><a href={to(`/runs/${n.runId}/output/${encodeURIComponent(n.node_key)}`)}>Output</a></td>
					</tr>
				{:else}
					<tr><td colspan="5" class="empty">No nodes yet.</td></tr>
				{/each}
			</tbody>
		</table>
	{:else}
		<p class="empty">Loading…</p>
	{/if}
</div>

<style>
	.run-page {
		display: flex;
		flex-direction: column;
		gap: 16px;
		padding: 20px 24px;
		overflow: auto;
	}
	.crumbs {
		display: flex;
		gap: 8px;
		color: var(--muted-foreground);
	}
	header {
		display: flex;
		align-items: center;
		gap: 12px;
	}
	h1 {
		margin: 0;
		font-size: 18px;
		font-weight: 600;
	}
	.facts {
		display: grid;
		grid-template-columns: max-content 1fr;
		gap: 6px 16px;
		margin: 0;
	}
	.facts dt {
		color: var(--muted-foreground);
	}
	.facts dd {
		margin: 0;
	}
	.mono {
		font-family: var(--font-mono);
	}
	.code {
		color: var(--muted-foreground);
	}
	.empty {
		color: var(--muted-foreground);
	}
</style>
