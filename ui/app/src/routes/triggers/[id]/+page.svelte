<script lang="ts">
	import { page } from '$app/state';
	import CodePreview from '@sqlstack/dagnet-ui/code-preview.svelte';
	import SensorPanel from '@sqlstack/dagnet-ui/sensor-panel.svelte';
	import TriggerDetail from '@sqlstack/dagnet-ui/trigger-detail.svelte';
	import Topbar from '$lib/components/app-topbar.svelte';
	import CalendarNotices from '$lib/components/calendar-notices.svelte';
	import Loading from '@sqlstack/ui-kit/loading.svelte';
	import { PRODUCT, to } from '$lib/app';
	import { readTrigger } from '$lib/jobs';
	import { triggerKindHelp, triggerKindLabel } from '$lib/labels';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { useNow } from '$lib/now.svelte';

	const id = $derived(page.params.id ?? '');
	const res = createResource((scope) => readTrigger(scope, id), ['triggers', 'ticks', 'runs', 'snapshot']);
	const now = useNow();
	const t = $derived(res.data ?? null);
</script>

<Topbar title={t ? `${t.name} · Trigger` : 'Trigger'} />
<CalendarNotices now={now.value} trigger={id} />
<div class="flex min-h-0 flex-1 flex-col">
	<div class="head">
		<a href={to('/triggers')} class="back">← Schedules and sensors</a>
		{#if t}
			<span class="name">{t.name}</span>
			<span class="faint" title={triggerKindHelp[t.kind]}>{t.inactive ? 'Not active on this snapshot' : t.state === 'running' ? 'On' : 'Paused'} · {triggerKindLabel[t.kind]} · {t.cadence}</span>
		{/if}
	</div>
	{#if res.error}
		<div class="msg err">Couldn't load this: {res.error}</div>
	{:else if res.data === null}
		<div class="msg">No schedule or sensor <code>{id}</code> in {place.current?.name}.</div>
	{:else if t?.inactive}
		<div class="msg">{t.description} {#if t.jobKey}Job: <a href={to(`/jobs/${t.jobKey}`)}>{t.jobKey}</a>.{/if} Only default runs schedules and sensors.</div>
	{:else if t}
		<TriggerDetail trigger={t} full={t} loading={false} now={now.value} {to} kindHelp={triggerKindHelp[t.kind]} kindLabel={triggerKindLabel[t.kind]}>
			{#snippet sensor(trigger)}
				<SensorPanel {trigger} now={now.value} {to} locationId={place.scope?.locationId ?? ''} />
			{/snippet}
			{#snippet code(declaration)}
				<CodePreview file="{declaration.sourceFile}:{declaration.line}" code={declaration.code.replace(/\n$/, '')} firstLine={declaration.line} maxLines={20} />
			{/snippet}
		</TriggerDetail>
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
		font-size: 17px;
		font-weight: 600;
	}
	.msg {
		padding: 14px 24px;
		color: var(--muted-foreground);
		font-size: 13px;
	}
	.err {
		color: var(--sb-error);
	}
	code {
		font-family: var(--font-mono);
		font-size: 11.5px;
	}
</style>
