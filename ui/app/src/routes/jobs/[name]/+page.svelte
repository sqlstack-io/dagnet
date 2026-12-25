<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import PlayIcon from '@lucide/svelte/icons/play';
	import { discoveredBoxes, setsInJob } from '@sqlstack/dagnet-ui/discovered';
	import GroupGrid from '@sqlstack/dagnet-ui/group-grid.svelte';
	import JobDetail from '@sqlstack/dagnet-ui/job-detail.svelte';
	import type { JobHost, PickedNode, SelectedMember } from '@sqlstack/dagnet-ui/job-detail';
	import { createDetailsPanel } from '@sqlstack/dagnet-ui/lineage/details-panel.svelte';
	import GraphBoundary from '@sqlstack/dagnet-ui/lineage/graph-boundary.svelte';
	import { pickNode } from '@sqlstack/dagnet-ui/lineage/graph-pick';
	import MemberGraph from '@sqlstack/dagnet-ui/lineage/member-graph.svelte';
	import { notWaitedLinks, waitLinks, waitReasons, type MemberInfo, type MemberSelection } from '@sqlstack/dagnet-ui/lineage/member-graph';
	import ScopeGraph from '@sqlstack/dagnet-ui/lineage/scope-graph.svelte';
	import { statusLabel } from '@sqlstack/dagnet-ui/catalog/build-status';
	import type { CatalogNode } from '@sqlstack/dagnet-ui/catalog/types';
	import { nodeLabel } from '@sqlstack/dagnet-ui/run-labels';
	import { isActiveRun } from '@sqlstack/dagnet-ui/run-status';
	import SelectionBar from '@sqlstack/dagnet-ui/selection/selection-bar.svelte';
	import SelectionChips from '@sqlstack/dagnet-ui/selection/selection-chips.svelte';
	import { createSelection } from '@sqlstack/dagnet-ui/selection/state.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import { PRODUCT, openRow, to } from '$lib/app';
	import { useCatalog, VOCABULARY } from '$lib/catalog';
	import { readDiscovered } from '$lib/discovered';
	import { groupHistory, jobRuns, listJobs, listTriggers, readJob, type DagJob } from '$lib/jobs';
	import { TRIGGER_CHANGES_REFUSED, poolText } from '$lib/labels';
	import { useNow } from '$lib/now.svelte';
	import { person } from '$lib/person.svelte';
	import { place } from '$lib/place.svelte';
	import { jobCommand } from '$lib/plan';
	import { createResource } from '$lib/resource.svelte';
	import { runPageClient } from '$lib/run-page';
	import { readRun } from '$lib/runs';

	const name = $derived(page.params.name ?? '');
	const job = createResource((scope) => readJob(scope, name), ['jobs', 'snapshot', 'triggers']);
	const runs = createResource((scope) => jobRuns(scope, name), ['runs']);
	const triggers = createResource(listTriggers, ['triggers', 'ticks']);
	const catalog = useCatalog();
	const now = useNow();

	const def = $derived<DagJob | null>(job.data ?? null);
	// A group's members as the jobs list reports them: node count, nodes and last run, for the member graph.
	const memberJobs = createResource(async (scope) => {
		if (def?.kind !== 'job_group') return null;
		const jobs = await listJobs(scope);
		return new Map<string, MemberInfo>(jobs.map((j) => [j.key, { nodeCount: j.nodeCount, lastRun: j.lastRun, description: j.description, nodes: j.nodes, sourceFile: j.sourceFile }]));
	}, ['jobs', 'runs', 'snapshot']);
	// The discovered sets with steps in this job, each framed in the graph under its asset.
	const discovered = createResource(readDiscovered, ['snapshot']);
	const jobSets = $derived(def ? setsInJob(discovered.data?.sets ?? [], def.nodes) : []);
	const boxes = $derived(discoveredBoxes(jobSets, def?.nodes ?? []));
	// Why members wait, node by node: as the snapshot publishes it, or worked out from lineage.
	const links = $derived(def?.groupMembers ? waitLinks(def.groupMembers, memberJobs.data ?? new Map(), catalog.data ?? []) : new Map());

	// The selection bar narrows the graph to what it selects inside the job, as on Lineage: clicks on the graph pick
	// nodes for the details panel and never narrow.
	const jobKeys = $derived(new Set(def?.nodes ?? []));
	const selection = createSelection({ url: true, within: () => (def ? jobKeys : null) });
	const selectionNames = $derived((catalog.data ?? []).filter((n) => jobKeys.has(n.key)).map((n) => ({ value: n.key, hint: n.folder })));
	/** The job's nodes the graph draws: those the selection holds, or all of them. */
	const shownKeys = $derived(selection.active && selection.keys ? (def?.nodes ?? []).filter((k) => selection.keys!.has(k)) : (def?.nodes ?? []));
	/** A group's members holding a selected node, each with only those nodes. */
	const shownMembers = $derived.by(() => {
		const all = def?.groupMembers ?? [];
		const keys = selection.active ? selection.keys : null;
		if (!keys || !memberJobs.data) return { members: all, info: memberJobs.data ?? new Map<string, MemberInfo>() };
		const info = new Map<string, MemberInfo>();
		for (const [k, m] of memberJobs.data) info.set(k, { ...m, nodes: m.nodes?.filter((n) => keys.has(n)) ?? null, nodeCount: m.nodes ? m.nodes.filter((n) => keys.has(n)).length : m.nodeCount });
		return { members: all.filter((m) => (info.get(m.jobKey)?.nodes?.length ?? 0) > 0), info };
	});
	const selectorOf = VOCABULARY.selectorOf;
	const words = (text: string) => text.trim().split(/\s+/).filter(Boolean);
	// A run is always reviewed on the plan page before it starts.
	const planOf = (select: string[] = [], exclude: string[] = []) => `/plan?cmd=${encodeURIComponent(jobCommand(name, select, exclude))}`;

	// A group's History tab: its members × its last 14 runs; `?tab=history` opens on it.
	const startOn = page.url.searchParams.get('tab') === 'history' ? 'history' : 'overview';
	// Nodes clicked in the graph, by catalog key, for the details panel; what runs is the selection bar's.
	let picked = $state<string[]>([]);
	// On a group's graph: the member job, or one of its nodes, selected.
	let memberSelection = $state<MemberSelection | null>(null);
	$effect(() => {
		if (def?.kind === 'job_group') picked = memberSelection?.node ? [memberSelection.node] : [];
	});
	// A group's sidebar works as Lineage's: closed until something is selected, then as the person last left it.
	const details = createDetailsPanel('job-group', () => !!memberSelection);
	const railOpen = $derived(def?.kind !== 'job_group' || details.open);
	const selectedMember = $derived(memberSelection && !memberSelection.node ? memberSelection.member : null);
	const memberDef = $derived(def?.groupMembers?.find((m) => m.jobKey === selectedMember) ?? null);
	const memberNotWaited = $derived(
		memberDef ? (memberDef.notWaitedFor ?? []).map((upstream) => ({ upstream, reasons: (notWaitedLinks([memberDef]).get(`${upstream}>${memberDef.jobKey}`) ?? []).slice(0, 5) })) : []
	);
	/** The member job selected on the graph, as the side panel shows it. */
	const member = $derived.by((): SelectedMember | null => {
		if (!selectedMember) return null;
		const facts = memberJobs.data?.get(selectedMember) ?? null;
		return {
			key: selectedMember,
			nodeCount: facts?.nodeCount,
			description: facts?.description,
			lastRun: facts?.lastRun,
			waits: def?.groupMembers ? waitReasons(selectedMember, def.groupMembers, links) : [],
			notWaited: memberNotWaited,
			startBy: memberDef?.startBy ?? null,
			notBefore: memberDef?.notBefore ?? null
		};
	});
	const byKey = $derived(new Map((catalog.data ?? []).map((n) => [n.key, n])));
	/** The nodes clicked in the graph, each with what the Catalog knows of it. */
	const pickedNodes = $derived(
		picked.flatMap((k): PickedNode[] => {
			const n = byKey.get(k);
			if (!n) return [];
			const status = statusLabel(n);
			const built = n.statusAt && status ? [{ label: 'Last build', tone: status.tone, value: status.label, at: n.statusAt }] : [];
			return [
				{
					key: n.key,
					kind: n.kindLine,
					description: n.description,
					facts: [
						...built,
						...(n.path ? [{ label: 'Defined in', path: true, value: n.path }] : [])
					]
				}
			];
		})
	);
	// While the job's latest run is active, its nodes show that run's progress: running, succeeded, failed.
	const latest = $derived(runs.data?.[0] ?? null);
	const liveRunId = $derived(latest && isActiveRun(latest.status) ? latest.id : null);
	const liveRun = createResource((scope) => (liveRunId ? readRun(scope, liveRunId) : Promise.resolve(null)), (): string[] => ['runs', ...(liveRunId ? [`run:${liveRunId}`] : [])]);
	const LIVE: Partial<Record<string, NonNullable<CatalogNode['liveStatus']>>> = { running: 'run', success: 'ok', warn: 'warn', failed: 'fail' };
	const liveCatalog = $derived.by(() => {
		const read = liveRun.data;
		const states = liveRunId && read?.run.id === liveRunId ? new Map(read.nodes.flatMap((n) => (LIVE[n.status] ? [[n.node_key, LIVE[n.status]!] as const] : []))) : null;
		if (!states?.size || !catalog.data) return catalog.data;
		return catalog.data.map((n) => (states.has(n.key) ? { ...n, liveStatus: states.get(n.key) } : n));
	});
	const groupRuns = createResource((scope) => (def?.kind === 'job_group' ? groupHistory(scope, name) : Promise.resolve(undefined)), ['runs']);
	const readNodes = $derived.by(() => {
		const scope = place.scope;
		return scope ? async (id: string) => (await runPageClient.getRunDetail(scope, id))?.nodes ?? null : null;
	});
	const targetBlocked = $derived(!!def?.targets && !def.targets.includes(place.scope?.target ?? ''));
	const runRefusal = $derived(targetBlocked ? `This job only runs on ${def?.targets?.join(', ')}` : place.can('job.run') ? undefined : 'Requires job.run');

	const host: JobHost<DagJob> = {
		to,
		openRow,
		nodeHref: (key) => to(`/catalog/${encodeURIComponent(key)}`),
		openNode: 'Open in Catalog ↗',
		toggle: () => {},
		narrowingTag: (narrowing, jobKey) => ({ text: 'partial', title: `Ran part of ${jobKey ?? 'the job'}: dgn build ${[...narrowing.select.map((s) => `-s ${s}`), ...narrowing.exclude.map((s) => `--exclude ${s}`)].join(' ')}` }),
		poolText,
		concurrencyHelp: (kind) => (kind === 'job_group' ? 'Members without their own limit run at most this many nodes together.' : "At most this many of the job's nodes run together in one run."),
		concurrency: { help: "How this job's runs share the location's workers with other runs." },
		exclusive: { label: 'Never alongside', value: 'A run building the same assets', help: 'A run waits while another run is building one of its assets.' },
		withheld: 'Hidden: reading variable values needs view on the job'
	};
</script>

<Topbar product={PRODUCT} title="Jobs" subject="{name} · Job">
	{#if selection.active && selection.countWithin && !selection.problem}
		<Button size="bar" variant="default" disabled={!!runRefusal} title={runRefusal} onclick={() => goto(to(planOf(words(selection.select), words(selection.exclude))))}><PlayIcon class="size-3.5 fill-current stroke-none" />Run {selection.countWithin} selected</Button>
	{:else}
		<Button size="bar" variant="default" disabled={!def || !!runRefusal} title={runRefusal} onclick={() => goto(to(planOf()))}><PlayIcon class="size-3.5 fill-current stroke-none" />Run</Button>
	{/if}
</Topbar>
{#key name}
	<JobDetail
		{name}
		{job}
		{runs}
		{triggers}
		sets={jobSets}
		now={now.value}
		locationName={place.current?.name}
		canToggle={false}
		refusal={TRIGGER_CHANGES_REFUSED}
		canSkip={false}
		{startOn}
		{railOpen}
		{member}
		picked={pickedNodes}
		graphReady={def?.kind === 'job_group' ? !!memberJobs.data : !!catalog.data}
		graphError={def?.kind === 'job_group' ? memberJobs.error : catalog.error}
		{host}
	>
		{#snippet selectionBar()}
			<SelectionBar {selection} names={selectionNames} total={def?.nodes.length ?? 0} build={false} copy={false}>
				{#snippet trailing()}
					{#if selection.active}<Button variant="outline" size="bar" onclick={() => ((selection.select = ''), (selection.exclude = ''))} title="Clear the selection and draw every node">Show all</Button>{/if}
				{/snippet}
			</SelectionBar>
		{/snippet}
		{#snippet graph()}
			{#if def?.kind === 'job_group'}
				<!-- A group draws its member jobs; each member's page draws that job's nodes. -->
				<GraphBoundary><MemberGraph members={shownMembers.members} info={shownMembers.info} catalog={catalog.data ?? []} {links} bind:selection={memberSelection} onpick={(pick, event) => pickNode(selection, selectorOf, pick, event)} details={{ open: details.open, toggle: details.toggle }} folders={{ get on() { return person.jobGraphFolders; }, set: (on) => person.setJobGraphFolders(on) }} /></GraphBoundary>
			{:else if catalog.data}
				{#key boxes.length}
					<GraphBoundary><ScopeGraph keys={shownKeys} catalog={liveCatalog ?? catalog.data} {boxes} onselect={(keys) => (picked = keys)} onpick={(key, event) => pickNode(selection, selectorOf, { node: key }, event)} /></GraphBoundary>
				{/key}
			{/if}
		{/snippet}
		{#snippet chips(select, exclude)}<SelectionChips {select} {exclude} />{/snippet}
		{#snippet history(members)}<GroupGrid {members} history={groupRuns.data} now={now.value} {readNodes} {nodeLabel} {to} />{/snippet}
		{#snippet code(declaration)}
			<p class="faint mono">{declaration.sourceFile}:{declaration.line}</p>
			<pre class="code">{declaration.code}</pre>
		{/snippet}
	</JobDetail>
{/key}

<style>
	.code {
		padding: 12px;
		overflow: auto;
		font-size: 12px;
	}
	.faint {
		color: var(--sb-text-faint);
		font-size: 12px;
	}
	.mono {
		font-family: var(--font-mono);
	}
</style>
