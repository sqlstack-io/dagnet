<script lang="ts">
	// DagNet's run page (@sqlstack/dagnet-ui/run-page/run-view.svelte): the header, a group run's root causes, the tree,
	// the selection bar and its narrowed rerun, the Log tab and the node's panel. `dgn server` doesn't draw a run's lineage yet.
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import RunHeader from '@sqlstack/dagnet-ui/run-head/run-header.svelte';
	import RunCounts from '@sqlstack/dagnet-ui/run-head/run-counts.svelte';
	import { COLOUR } from '@sqlstack/dagnet-ui/run-head/figures';
	import { nodeCounts } from '@sqlstack/dagnet-ui/run-head/node-counts';
	import { narrowingFact, runFacts } from '@sqlstack/dagnet-ui/run-head/facts';
	import NodeDrawer from '@sqlstack/dagnet-ui/run-drawers/node-drawer.svelte';
	import { errorHeadline, errorTextOf } from '@sqlstack/dagnet-ui/run-drawers/node-errors';
	import { skipCauses } from '@sqlstack/dagnet-ui/run-drawers/skips';
	import RunView from '@sqlstack/dagnet-ui/run-page/run-view.svelte';
	import type { RunViewHost } from '@sqlstack/dagnet-ui/run-page/run-view';
	import { runState } from '@sqlstack/dagnet-ui/run-page/state.svelte';
	import type { DetailsProvenance } from '@sqlstack/dagnet-ui/run-drawers/details-drawer';
	import LogTab from '@sqlstack/dagnet-ui/run-pane/log-tab.svelte';
	import Pane from '@sqlstack/dagnet-ui/run-pane/run-tabs.svelte';
	import type { LogPart } from '@sqlstack/dagnet-ui/run-pane/log';
	import { jobTree, runTree } from '@sqlstack/dagnet-ui/run-tree/run-tree';
	import { latestAttempts } from '@sqlstack/dagnet-ui/run-tree/members';
	import { rootCauses } from '@sqlstack/dagnet-ui/run-tree/job-outcomes';
	import { runTerms } from '@sqlstack/dagnet-ui/run-tree/run-terms';
	import type { Run, RunNode } from '@sqlstack/dagnet-ui/runs';
	import { launches, noteLaunched } from '@sqlstack/dagnet-ui/launches.svelte';
	import { to } from '$lib/app';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { jobDefinitions, jobRuns } from '$lib/jobs';
	import { live } from '$lib/live.svelte';
	import type { components } from '@sqlstack/dagnet-ui/schema';
	import { follower, post, runPageClient, type DagDetail, type DagEvent } from '$lib/run-page';
	import RerunButton from '@sqlstack/dagnet-ui/run-menus/rerun-button.svelte';
	import SelectionActions from '@sqlstack/dagnet-ui/run-menus/selection-actions.svelte';
	import SelectionBar from '@sqlstack/dagnet-ui/selection/selection-bar.svelte';
	import { createSelection } from '@sqlstack/dagnet-ui/selection/state.svelte';
	import { planHref } from '$lib/plan';
	import { nodeLabel } from '@sqlstack/dagnet-ui/run-labels';
	import { DETAILS_DRAWER, LOG_TAB, NODE_DRAWER, NODE_MENU, PREPARATION, TREE_VIEW, clock, failureOutput, jobDrawer, logParts, retryRefusals, type DagLine } from '$lib/run-log.svelte';

	let { runId, served }: { runId: string; served: components['schemas']['PublicationSummary'] | null } = $props();

	type RetryPlan = components['schemas']['RetryPlan'];
	let approval = $state<{ plan: RetryPlan; resolve: (accepted: boolean) => void } | null>(null);
	const client: typeof runPageClient = {
		...runPageClient,
		async retryGroupMember(scope, group, job, kind) {
			if (kind !== 'unfinished_nodes') return runPageClient.retryGroupMember(scope, group, job, kind);
			const request = { run_id: crypto.randomUUID(), job_group_run_id: group, job_key: job, scope: kind, reason: 'Retried from the web UI' };
			const plan = await post<RetryPlan | null>('/runs/retry-member/plan', request);
			if (plan) {
				const accepted = await new Promise<boolean>((resolve) => (approval = { plan, resolve }));
				if (!accepted) return '';
				await post('/runs/retry-member/confirm', { request, plan });
			} else await post('/runs/retry-member', request);
			return request.run_id;
		}
	};

	const app = {
		get scope() {
			return place.scope;
		},
		get now() {
			return clock.now;
		},
		snapshot: null,
		// dgn server checks view on each read it answers, so the page asks for every node's error and shows a refusal.
		can: (capability: string) => capability === 'view.evidence',
		client
	};
	const NO_CATALOG = new Map<string, { path: string; tags?: string[] }>();
	const TREE_HOST = { folderOf: () => '', canSelectByPath: () => false };

	const HOST: RunViewHost<Run, RunNode, DagEvent, DetailsProvenance> = {
		app,
		demo: false,
		to,
		tree: TREE_VIEW,
		jobDrawer: jobDrawer((jobKey, limit) => createResource(async (scope) => (await jobRuns(scope, jobKey())).slice(0, limit), ['runs'])),
		detailsDrawer: DETAILS_DRAWER,
		nodeMenu: {
			...NODE_MENU,
			get approval() {
				if (!approval) return null;
				const { plan, resolve } = approval;
				return {
					title: `Retry on v${plan.generation}?`,
					body: plan.rebuild.length ? `To use v${plan.generation}, the retry also rebuilds ${plan.rebuild.map(nodeLabel).join(', ')}. This gives the remaining jobs their inputs on the new version.` : 'The retry and remaining jobs will use this version.',
					confirm: 'Retry',
					answer(accepted: boolean) {
						approval = null;
						resolve(accepted);
					}
				};
			}
		},
		keys: { groupSplit: 'dagnet.run.groupSplit', jobSplit: 'dagnet.run.jobSplit', treeColumn: 'dagnet.run.treeColumn' },
		doneWord: () => 'done',
		preparation: PREPARATION.preparation,
		preparations: PREPARATION.preparations
	};

	const follow = follower();
	// svelte-ignore state_referenced_locally
	const core = runState<Run, RunNode, DagDetail, 'build', DagEvent, Awaited<ReturnType<typeof follow>>, ReturnType<typeof createSelection>, 'log'>(
		{
			app,
			resource: (load, topics) => createResource((scope) => load(runPageClient, scope), topics ?? []),
			selection: (initial) => createSelection({ initial }),
			open: (path) => goto(to(path)),
			workOf: () => 'build',
			errorMessage: (error) => (error instanceof Error ? error.message : String(error)),
			noErrorText: 'you may not view node error text here',
			asked: 'its run process was told to stop'
		},
		runId,
		(id, ended) => follow(place.scope!, id, ended)
	);
	/** A new run of the picked nodes of this run, and with `downstream` what depends on them in it; opens it. */
	async function rerunSelection(downstream: boolean, picked: { select: string; exclude: string }) {
		const named = new Set(picked.select.split(/\s+/).filter(Boolean));
		const out = new Set(picked.exclude.split(/\s+/).filter(Boolean));
		const inRun = new Set(core.countedNodes.map((n) => n.nodeKey));
		const nodes = new Set([...inRun].filter((key) => named.has(nodeLabel(key)) && !out.has(nodeLabel(key))));
		for (let grew = downstream; grew; ) {
			grew = false;
			for (const edge of core.edges) {
				if (nodes.has(edge.from) && inRun.has(edge.to) && !nodes.has(edge.to)) {
					nodes.add(edge.to);
					grew = true;
				}
			}
		}
		const id = crypto.randomUUID();
		await post('/runs/rerun', { run_id: id, source_run_id: runId, from_failure: false, priority: 0, reason: 'Rerun from the web UI', nodes: [...nodes] });
		noteLaunched(id);
		await goto(to(`/runs/${id}`));
	}
	// The page's state with the one action the app adds, a rerun of the picked nodes.
	// The core's members are copied as they are defined, getters included: a spread would read each once, here.
	const view = Object.defineProperties({}, { ...Object.getOwnPropertyDescriptors(core), rerunSelection: { value: rerunSelection } }) as typeof core & { rerunSelection: typeof rerunSelection };
	// The selection bar names the run's nodes, and suggests the run's own terms (`run:failed` and the like).
	const names = $derived([...new Map(view.nodes.map((n) => [nodeLabel(n.nodeKey), { value: nodeLabel(n.nodeKey), hint: n.jobKey ?? '' }])).values()]);
	/** Plan these: the selection as the run's job would build it, narrowed after a comma; none for an ad-hoc run. */
	const planLink = $derived.by(() => {
		const run = view.run;
		const words = view.selection.select.trim().split(/\s+/).filter(Boolean);
		if (!run?.jobKey || !words.length) return null;
		const whole = `${run.kind === 'job_group' ? 'job_group' : 'job'}:${run.jobKey}`;
		return to(planHref({ select: words.map((w) => `${whole},${w}`).join(' '), exclude: view.selection.exclude }));
	});
	const linkedNode = page.url.searchParams.get('node');
	if (linkedNode) view.openDrawer(linkedNode);

	const detail = $derived(view.detail);
	const rebuilt = $derived.by(() => {
		const results = new Map<number, Set<string>>();
		if (!detail?.children.some((child) => child.rerunOfRunId)) return results;
		const children = new Map(detail.children.map((child) => [child.id, child]));
		const finished = new Map<string, Set<string>>();
		for (const node of detail.nodes) {
			if (node.status !== 'success' && node.status !== 'warn') continue;
			const keys = finished.get(node.runId) ?? new Set<string>();
			keys.add(node.nodeKey);
			finished.set(node.runId, keys);
		}
		for (const child of detail.children) {
			const version = child.snapshotGeneration;
			if (version == null || !child.rerunOfRunId) continue;
			let prior = children.get(child.rerunOfRunId);
			if (!prior || prior.snapshotGeneration === version) continue;
			while (prior) {
				for (const key of finished.get(prior.id) ?? []) {
					if (!finished.get(child.id)?.has(key)) continue;
					const names = results.get(version) ?? new Set<string>();
					names.add(nodeLabel(key));
					results.set(version, names);
				}
				prior = prior.rerunOfRunId ? children.get(prior.rerunOfRunId) : undefined;
			}
		}
		return results;
	});
	const skipped = $derived(view.run?.skippedVersions.findLast((s) => s.reason === 'group_retry') ?? view.run?.skippedVersions.at(-1));
	const memberVersion = $derived(latestAttempts(detail?.children ?? []).find((c) => c.jobKey === skipped?.job && (skipped?.reason !== 'group_retry' || c.rerunOfRunId))?.snapshotGeneration);
	const currentJobs = createResource(jobDefinitions, ['snapshot'], {
		scope: () => skipped?.reason === 'group_retry' && !place.snapshot ? place.scope : null
	});
	const current = $derived.by(() => {
		const scope = place.scope;
		const jobs = currentJobs.data;
		if (!scope || !served || !jobs || currentJobs.loading || currentJobs.error || live.of(`${scope.locationId}/${scope.target}`) !== 'live') return null;
		if (jobs.some((job) => job.snapshot_id !== served.snapshot_id)) return null;
		return { version: served.generation, exists: jobs.some((job) => job.kind === 'job_group' && job.job_key === view.run?.jobKey) };
	});
	/** A run as a read's error names it: a job run by its job, the page's own run as this run. */
	function runName(id: string): string {
		if (id === runId) return 'this run';
		const child = view.detail?.children.find((c) => c.id === id);
		return child?.jobKey ?? id.slice(0, 8);
	}
	/** The Plan page's start of this run, until the server lists it. */
	const launch = $derived(launches.get(runId));
	function back() {
		// Forgetting the launch takes its card away, so its plan's address is read first.
		const plan = launch?.back;
		launches.delete(runId);
		void goto(to(plan ?? '/runs'), { replaceState: !!plan });
	}
	const cancelRequested = $derived(!!view.run?.cancelRequestedAt);
	/** What a rerun of this ended run can build again: what didn't succeed, or everything it selected. */
	const counts = $derived(nodeCounts(view.countedNodes, view.active));
	const unfinished = $derived(view.countedNodes.length - counts.built);
	function rerunRows() {
		const all = { key: 'all', label: 'Rerun all', description: 'Runs every node this run selected again', count: String(view.countedNodes.length) };
		return unfinished ? [{ key: 'failed', label: 'Rerun failed', description: "Runs the nodes that didn't succeed again", count: String(unfinished) }, all] : [all];
	}
	const isGroup = $derived(!!detail?.children.length);
	const tree = $derived(!detail ? [] : isGroup ? runTree(detail.children, view.currentNodes, NO_CATALOG, TREE_HOST) : jobTree(runId, view.currentNodes, NO_CATALOG, TREE_HOST));
	const terms = $derived(runTerms(view.currentNodes, view.countedNodes, tree, () => undefined, runId, view.active, () => ''));
	const runSelectors = $derived(terms.filter((t) => t.kind === 'run').map((t) => ({ insert: t.value, type: null, label: t.value, hint: t.hint, count: t.count, complete: true })));
	const narrowed = $derived(view.run?.narrowing ? [narrowingFact(view.run.narrowing, { text: 'partial', title: `Ran part of ${view.run.jobKey ?? 'the job'}; the full selection is under Details` })] : []);
	const facts = $derived(view.run ? runFacts(view.run, { work: null, selected: null, narrowed, retried: 0, versions: [], versionsTitle: '' }) : []);

	// The Log tab: one part per run, every node's outcome line among its events and what it printed.
	const held = new Map<string, LogPart<DagEvent, RunNode, DagLine>>();
	const skipCause = $derived(skipCauses(view.nodes, view.edges));
	const excerpts = $derived(failureOutput(view.nodes, view.runLogs));
	// The server returns error text separately, only for failed rows the person has seen.
	const logNodes = $derived(view.nodes.map((node) => {
		if (node.status !== 'failed') return node;
		const read = view.nodeError(node);
		const failure = view.nodeErrorFailure(node);
		if (!read && !failure) return node;
		const line = excerpts.get(`${node.runId}/${node.nodeKey}`);
		const text = errorTextOf(node, read) || failure || (line ? `From Output: ${line.message}` : 'No error text recorded');
		return { ...node, errorCode: node.errorCode ?? read?.errorCode ?? null, errorMessage: errorHeadline(text), errorDetail: text };
	}));
	const parts = $derived(logParts(view.runLogs, { nodes: logNodes, skipCause, edges: view.edges }, held));
	const logCount = $derived(parts.reduce((sum, p) => sum + p.length, 0));
	let printed = $state(false);
	const attempts = $derived(!detail ? [] : isGroup ? latestAttempts(detail.children) : [detail.run]);
	const refusals = $derived(retryRefusals(attempts, view.currentNodes, view.runLogs));
	const causes = $derived(rootCauses(detail?.children ?? [], detail?.rootFailures ?? [], view.currentNodes).map(cause => {
		const refusal = refusals.get(cause.run.id);
		return refusal && !cause.failedNodes.length ? { ...cause, failedNodes: [refusal.nodeKey] } : cause;
	}));
</script>

<RunView host={HOST} {view} {runId} {tree} grouped {terms} groupCauses={causes} tagsOf={() => []} hasBottom {launch} onback={back}>
	{#snippet header()}
		<RunHeader
			run={view.run}
			{runId}
			loadError={view.detailRes.error}
			missing={view.detailRes.error === null && !view.detailRes.loading && !detail}
			starting={view.starting}
			selection={[]}
			{facts}
			active={view.active}
			{clock}
			{to}
			cancel={{
				title: cancelRequested ? 'Cancel already requested; the run process stops the run' : 'Stops the run: its run process stops after the node it is building',
				disabled: cancelRequested || view.busy !== null,
				requested: cancelRequested,
				armed: view.cancelArmed,
				busy: view.busy === 'cancel',
				go: () => view.cancel(),
				disarm: () => view.disarmCancel()
			}}
			details={{ open: view.showDetails, title: 'Where and how this run ran', toggle: () => view.toggleDetails() }}
			actionError={view.actionError}
		>
			{#snippet note()}
				{#if skipped?.reason === 'group_retry' && memberVersion != null}
					<span>Retry uses v{memberVersion}.
						{#if current?.version === memberVersion}This is the current version.
						{:else if current?.exists}Start a new group run to use the current version (v{current.version}).
						{:else if current}The current version (v{current.version}) no longer includes this group.
						{:else if skipped.generation > memberVersion}Skipped v{skipped.generation}.{/if}</span>
				{:else if skipped?.reason === 'group_started' && memberVersion != null}
					<span>Skipped v{skipped.generation}: the group started on v{memberVersion}.</span>
				{:else if skipped}
					<span>Skipped v{skipped.generation}: {skipped.message}</span>
				{/if}
			{/snippet}
			{#snippet actions()}
				{#if view.run && !view.active}
					<RerunButton
						label={unfinished ? 'Rerun failed' : 'Rerun'}
						quiet={view.run.status === 'success'}
						disabled={view.busy !== null}
						busy={view.busy === 'retry'}
						rows={rerunRows}
						pick={(row) => view.rerun(row.key === 'failed')}
					/>
				{/if}
			{/snippet}
			<RunCounts {view} {counts} done={(fig) => [fig('built', counts.built - counts.warned, 'succeeded', { text: 'outcome:success', label: 'succeeded' }, undefined, COLOUR.ok)]} />
		</RunHeader>
	{/snippet}
	{#snippet failure()}{/snippet}
	{#snippet notices()}
		{#each attempts as attempt}
			{@const refusal = refusals.get(attempt.id)}
			{#if refusal}
				<p class="rebuilt" role="alert"><strong>From Output:</strong> <code>{refusal.prefix}</code> <span>{refusal.message}</span></p>
			{:else if attempt.status === 'failed' && attempt.parentRunId && attempt.rerunOfRunId && !view.runLogs.some(log => log.id === attempt.id && log.output.length)}
				<p class="rebuilt"><a href={to(`/runs/${attempt.id}/output/run`)}>See Output for {attempt.jobKey}</a></p>
			{/if}
		{/each}
		{#each [...rebuilt] as [version, inputs]}
			<p class="rebuilt">The retry rebuilt {[...inputs].join(', ')} on v{version} because the remaining jobs need those results.</p>
		{/each}
	{/snippet}
	{#snippet toolbar(leading, onrerun)}
		<SelectionBar selection={view.selection} {names} runs={runSelectors} total={view.currentNodes.length} build={false} copy={false} {leading}>
			{#snippet trailing()}
				<SelectionActions count={view.selected.length} {onrerun} planHref={planLink} />
			{/snippet}
		</SelectionBar>
	{/snippet}
	{#snippet graph()}<p class="faint graph">dgn server doesn't draw a run's lineage yet.</p>{/snippet}
	{#snippet tabs()}
		<Pane
			tabs={[{ value: 'log', label: 'Log', count: logCount }]}
			tab="log"
			log="log"
			onshowall={() => {}}
			{logCount}
			logQuery={view.logQuery}
			{printed}
			active={view.active}
			memory={view.memory}
			notice={view.followNotice}
			readError={view.followRes.error}
			loadedBefore={!!view.followRes.data}
			nameOf={runName}
		>
			<LogTab host={LOG_TAB} {parts} grouped={isGroup} runId={view.run?.id ?? runId} bind:printed bind:query={view.logQuery} memory={view.memory} runTerms={terms} onnode={(key) => view.focusNode(key, 'log')} onopenfailure={(n) => view.loadNodeErrors([n])} onshownfailures={(ns) => view.loadNodeErrors(ns)} />
		</Pane>
	{/snippet}
	{#snippet nodeDrawer()}
		{@const n = view.currentNodes.find((x) => x.nodeKey === view.drawer)}
		{#if n}<NodeDrawer host={NODE_DRAWER} {view} node={n} />{/if}
	{/snippet}
</RunView>

<style>
	.rebuilt { padding: 8px 24px; font-size: 13px; overflow-wrap: anywhere; }
	.rebuilt code { color: var(--sb-error); }
	.rebuilt span { display: block; margin-top: 4px; }
	.faint {
		color: var(--muted-foreground);
	}
	.graph {
		padding: 16px 24px;
		font-size: 13px;
	}
</style>
