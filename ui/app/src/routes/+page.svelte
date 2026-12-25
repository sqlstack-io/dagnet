<script lang="ts">
	import type { Problem } from '@sqlstack/dagnet-ui/problems';
	import { shortRunId } from '@sqlstack/dagnet-ui/run-id';
	import { runStatusLabel, runStatusTone } from '@sqlstack/dagnet-ui/run-status';
	import type { Run } from '@sqlstack/dagnet-ui/runs';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { plural } from '@sqlstack/ui-kit/counts';
	import RelativeTime from '@sqlstack/ui-kit/list/relative-time.svelte';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import Loading from '@sqlstack/ui-kit/loading.svelte';
	import Panel from '@sqlstack/ui-kit/panel.svelte';
	import { formatAgo, formatIn, formatStamp } from '@sqlstack/ui-kit/time';
	import { PRODUCT, to } from '$lib/app';
	import { listProblems, readTargetHealth, verdictWords } from '$lib/health';
	import { listTriggers } from '$lib/jobs';
	import { listLostRuns } from '$lib/lost-runs';
	import { useNow } from '$lib/now.svelte';
	import { lostRunCount, nextDue, readRunsAttention, SHOWN } from '$lib/overview';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';

	const now = useNow();
	/** A location that goes quiet sends no change, so its health reads again well inside the 90 s it takes to count as quiet. */
	const STALE_CHECK_MS = 30_000;
	const health = createResource((scope) => readTargetHealth(scope, place.current?.name ?? scope.locationId, Date.now()), ['location_health', 'snapshot'], { everyMs: STALE_CHECK_MS });
	const runs = createResource((scope) => readRunsAttention(scope, Date.now()), ['runs']);
	const problems = createResource((scope) => listProblems(scope, Date.now()), ['location_health', 'ticks', 'snapshot'], { everyMs: STALE_CHECK_MS });
	const lost = createResource(listLostRuns, ['runs']);
	const triggers = createResource(listTriggers, ['ticks', 'snapshot']);
	const verdict = $derived(health.data ? verdictWords(health.data.verdict) : null);
	const live = $derived(health.data?.instances.filter((i) => i.state === 'live').length ?? 0);
	const due = $derived(nextDue(triggers.data ?? []).slice(0, SHOWN));
	const lostRuns = $derived(lostRunCount(lost.data));
	const tone = (p: Problem) => (p.severity === 'critical' ? 'var(--sb-error)' : 'var(--sb-warning)');
</script>

{#snippet runList(list: Run[] | undefined, empty: string)}
	{#if !list}
		<Loading />
	{:else}
		<ul class="rows">
			{#each list.slice(0, SHOWN) as r (r.id)}
				<li>
					<StatusLabel tone={runStatusTone[r.status]} label={runStatusLabel[r.status]} />
					<a class="link" href={to(`/runs/${r.id}`)}><code>{shortRunId(r.id)}</code></a>
					<span class="grow">{r.jobKey ?? 'ad hoc'}{#if r.triggerName && r.triggerName !== r.jobKey}<span class="muted">&nbsp;· {r.triggerName}</span>{/if}</span>
					<span class="muted"><RelativeTime value={formatAgo(r.endedAt ?? r.startedAt ?? r.queuedAt, now.value)} exact={formatStamp(r.endedAt ?? r.startedAt ?? r.queuedAt)} /></span>
				</li>
			{:else}
				<li class="muted">{empty}</li>
			{/each}
		</ul>
		{#if list.length > SHOWN}<a class="more link" href={to('/runs')}>All {plural(list.length, 'run')} on Runs</a>{/if}
	{/if}
{/snippet}

<Topbar product={PRODUCT} title="Overview" subject={place.current?.name} />
<div class="flex min-h-0 flex-1 flex-col overflow-auto">
	<a class="strip" href={to('/locations')} data-testid="health-strip">
		{#if health.error}
			<span class="err">Couldn't read this location's health: {health.error}</span>
		{:else if verdict && health.data}
			<StatusLabel tone={verdict.color} label={verdict.label} />
			<span class="muted">{place.current?.name} · {health.data.target}</span>
			<span class="muted">{live ? plural(live, 'location agent') + ' checking in' : 'no location agent checking in'}</span>
			{#if health.data.snapshot}<span class="muted">version {health.data.snapshot.generation} deployed {formatAgo(health.data.snapshot.publishedAt, now.value)}</span>{/if}
		{:else}
			<Loading />
		{/if}
	</a>

	<div class="grid">
		<Panel title="Failed" note="last 24 hours">
			{#if runs.error}<p class="err">{runs.error}</p>{:else}{@render runList(runs.data?.failed, 'No run failed in the last 24 hours.')}{/if}
		</Panel>
		<Panel title="Running" note={runs.data ? plural(runs.data.running.length, 'run') : undefined}>
			{#if runs.error}<p class="err">{runs.error}</p>{:else}{@render runList(runs.data?.running, 'Nothing is queued or running.')}{/if}
		</Panel>
		<Panel title="Needs attention">
			{#if problems.error}
				<p class="err">{problems.error}</p>
			{:else if !problems.data}
				<Loading />
			{:else}
				<ul class="rows">
					{#each problems.data.slice(0, SHOWN) as p (p.id)}
						<li><StatusLabel tone={tone(p)} label={p.stopsRuns ? 'Stops runs' : 'Problem'} /><span class="grow">{p.message}</span></li>
					{/each}
					{#if lostRuns}
						<li><StatusLabel tone="var(--sb-warning)" label="Lost runs" /><a class="grow link" href={to('/maintenance')}>{plural(lostRuns, 'lost run')} {lostRuns === 1 ? 'holds' : 'hold'} nodes other runs wait for</a></li>
					{/if}
					{#if lost.error}<li class="muted">Couldn't read lost runs: {lost.error}</li>{/if}
					{#if !problems.data.length && !lostRuns && !lost.error}<li class="muted">No open problems and no lost runs.</li>{/if}
				</ul>
				{#if problems.data.length}<a class="more link" href={to('/locations')}>Locations</a>{/if}
			{/if}
		</Panel>
		<Panel title="Next triggers">
			{#if triggers.error}
				<p class="err">{triggers.error}</p>
			{:else if !triggers.data}
				<Loading />
			{:else}
				<ul class="rows">
					{#each due as t (t.id)}
						<li>
							<a class="grow link" href={to(`/triggers/${t.id}`)}>{t.name}</a>
							<span class="muted">{t.jobKey ?? ''}</span>
							<span title={formatStamp(t.nextDueAt ?? undefined)}>{formatIn(t.nextDueAt ?? undefined, now.value)}</span>
						</li>
					{:else}
						<li class="muted">No running trigger is due.</li>
					{/each}
				</ul>
			{/if}
		</Panel>
	</div>
</div>

<style>
	.strip {
		display: flex;
		flex-wrap: wrap;
		gap: 14px;
		align-items: center;
		padding: 12px 24px;
		border-bottom: 1px solid var(--border);
		font-size: 12.5px;
	}
	.grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(420px, 1fr));
		gap: 20px;
		padding: 20px 24px;
	}
	.rows {
		display: grid;
		gap: 8px;
		font-size: 12.5px;
	}
	.rows li {
		display: flex;
		gap: 10px;
		align-items: baseline;
	}
	.grow {
		flex: 1;
		min-width: 0;
	}
	.more {
		display: inline-block;
		margin-top: 10px;
		font-size: 12px;
	}
	.link {
		color: var(--primary);
	}
	.muted {
		color: var(--muted-foreground);
	}
	.err {
		color: var(--sb-error);
		font-size: 12.5px;
	}
</style>
