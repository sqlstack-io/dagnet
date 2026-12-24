<script lang="ts">
	import { page } from '$app/state';
	import JobDetail from '@sqlstack/dagnet-ui/job-detail.svelte';
	import type { JobFacts, JobHost } from '@sqlstack/dagnet-ui/job-detail';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { PRODUCT, openRow, to } from '$lib/app';
	import { jobRuns, listTriggers, readJob } from '$lib/jobs';
	import { TRIGGER_CHANGES_REFUSED, poolText } from '$lib/labels';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { useNow } from '$lib/now.svelte';

	const name = $derived(page.params.name ?? '');
	const job = createResource((scope) => readJob(scope, name), ['jobs', 'snapshot', 'triggers']);
	const runs = createResource((scope) => jobRuns(scope, name), ['runs']);
	const triggers = createResource(listTriggers, ['triggers', 'ticks']);
	const now = useNow();

	const host: JobHost<JobFacts> = {
		to,
		openRow,
		nodeHref: (key) => to(`/runs?node=${encodeURIComponent(key)}`),
		openNode: 'Show its runs ↗',
		toggle: () => {},
		narrowingTag: (narrowing, jobKey) => ({ text: 'partial', title: `Ran part of ${jobKey ?? 'the job'}: dgn build ${[...narrowing.select.map((s) => `-s ${s}`), ...narrowing.exclude.map((s) => `--exclude ${s}`)].join(' ')}` }),
		poolText,
		concurrencyHelp: (kind) => (kind === 'job_group' ? 'Members without their own limit run at most this many nodes together.' : "At most this many of the job's nodes run together in one run."),
		concurrency: { help: "How this job's runs share the location's workers with other runs." },
		exclusive: { label: 'Never alongside', value: 'A run building the same assets', help: 'A run waits while another run is building one of its assets.' },
		withheld: 'Hidden: reading variable values needs view on the job'
	};
</script>

<Topbar product={PRODUCT} title={name} />
{#key name}
	<JobDetail
		{name}
		{job}
		{runs}
		{triggers}
		sets={[]}
		now={now.value}
		locationName={place.current?.name}
		canToggle={false}
		refusal={TRIGGER_CHANGES_REFUSED}
		canSkip={false}
		railOpen
		member={null}
		picked={[]}
		graphReady={false}
		graphError="dgn server doesn't draw a job's graph yet."
		{host}
	>
		{#snippet selectionBar()}{/snippet}
		{#snippet graph()}{/snippet}
		{#snippet chips(select, exclude)}
			<code class="chip">{select || 'everything'}</code>{#if exclude}<code class="chip">excluding {exclude}</code>{/if}
		{/snippet}
		{#snippet history(members)}
			<ol class="members">{#each members as member (member)}<li><a href={to(`/jobs/${member}`)}>{member}</a></li>{/each}</ol>
		{/snippet}
		{#snippet code(declaration)}
			<p class="faint mono">{declaration.sourceFile}:{declaration.line}</p>
			<pre class="code">{declaration.code}</pre>
		{/snippet}
	</JobDetail>
{/key}

<style>
	.chip {
		padding: 1px 6px;
		margin-right: 6px;
		border-radius: 4px;
		background: var(--sb-surface-2, rgba(127, 127, 127, 0.15));
		font-size: 12px;
	}
	.members {
		padding: 16px 24px;
		list-style: decimal inside;
	}
	.code {
		padding: 12px;
		overflow: auto;
		font-size: 12px;
	}
</style>
