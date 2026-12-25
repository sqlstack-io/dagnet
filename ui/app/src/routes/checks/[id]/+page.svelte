<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import PlayIcon from '@lucide/svelte/icons/play';
	import CheckView from '@sqlstack/dagnet-ui/check-page/check-view.svelte';
	import { checkOutcomeLabel, checkOutcomeTone } from '@sqlstack/dagnet-ui/checks';
	import { shortRunId } from '@sqlstack/dagnet-ui/run-id';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';
	import { PRODUCT, to } from '$lib/app';
	import { bareName, readCheck } from '$lib/checks';
	import { useNow } from '$lib/now.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { planHref } from '$lib/selection';

	const id = $derived(page.params.id ?? '');
	const res = createResource((scope) => readCheck(scope, id), ['checks', 'runs', 'snapshot']);
	const now = useNow();
	const shown = $derived(res.data);
	const latest = $derived(shown?.results[0] ?? null);
	const history = $derived((shown?.results ?? []).map((e) => ({ ...e, run: { label: shortRunId(e.fingerprintRunId), title: `The run that evaluated it: ${e.fingerprintRunId}`, href: to(`/runs/${e.fingerprintRunId}`) } })));
	const refusal = $derived(place.can('job.run') ? null : 'Requires job.run');
</script>

<Topbar product={PRODUCT} title="Checks" subject="{bareName(id)} · Check">
	{#if shown}
		<span title={refusal ?? 'Open the plan for running this check'}>
			<Button size="bar" variant="default" disabled={refusal !== null} onclick={() => goto(to(planHref({ select: id, exclude: '' })))}><PlayIcon class="size-3.5 fill-current stroke-none" />Run check</Button>
		</span>
	{/if}
</Topbar>

<CheckView
	{id}
	name={shown === undefined ? undefined : shown ? shown.check.name : null}
	outcome={latest?.outcome ?? null}
	facts={shown ? { text: 'asset check · pass or fail', title: 'An asset check passes when its function returns, and fails when it raises' } : null}
	backHref={to('/checks')}
	error={res.error}
	now={now.value}
	{history}
	evaluationMode="violations"
	results={false}
	historyHelp="The newest results of the check in each run that ran it."
	definition={[
		{ label: 'Kind', value: 'Asset check' },
		{ label: 'Checks', value: shown?.check.checks.join(', ') || '—', mono: true }
	]}
	node={shown?.check.reads.map((key) => ({ label: key, href: to(`/catalog/${encodeURIComponent(key)}?tab=checks`) })) ?? null}
	latest={latest
		? [
				{ label: 'Outcome', value: checkOutcomeLabel[latest.outcome], tone: checkOutcomeTone[latest.outcome] },
				{ label: 'Last checked', value: `${formatAgo(latest.evaluatedAt, now.value)} · ${formatStamp(latest.evaluatedAt)}` },
				{ label: 'Run', value: shortRunId(latest.fingerprintRunId), title: latest.fingerprintRunId, mono: true }
			]
		: null}
>
	{#snippet missing()}There's no check <code>{id}</code> in {place.current?.name}'s current snapshot.{/snippet}
</CheckView>
