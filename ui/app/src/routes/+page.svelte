<script lang="ts">
	import { untrack } from 'svelte';
	import { acknowledgementOf, clearedAcknowledgements, clearedWithdrawalId, CLEARED_REASON, snoozeWords } from '@sqlstack/dagnet-ui/attention-conditions';
	import { buildGroups, cappedFolders } from '@sqlstack/dagnet-ui/catalog/folders';
	import { recentDeployRows } from '@sqlstack/dagnet-ui/changes';
	import OverviewView from '@sqlstack/dagnet-ui/overview.svelte';
	import type { FolderRows } from '@sqlstack/dagnet-ui/overview';
	import { runStatusLabel } from '@sqlstack/dagnet-ui/run-status';
	import Topbar from '$lib/components/app-topbar.svelte';
	import { noun } from '@sqlstack/ui-kit/counts';
	import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';
	import { PRODUCT, to } from '$lib/app';
	import { attentionItems, attentionViews, presentConditions, visibleCondition, type AttentionItem } from '$lib/attention';
	import { listCatalog } from '$lib/catalog';
	import { listChecks } from '$lib/checks';
	import { listProblems } from '$lib/health';
	import { listTriggers } from '$lib/jobs';
	import { listLostRuns } from '$lib/lost-runs';
	import { useNow } from '$lib/now.svelte';
	import { readTimeline } from '$lib/timeline';
	import { acknowledgeCondition, acknowledgeRun, readConditionAcknowledgements, readRecentRuns, readRunAcknowledgements } from '$lib/overview';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { locationKey } from '$lib/settings';
	import { listSnapshots, nodeChangeGroups } from '$lib/snapshots';

	const now = useNow();
	/** A location that goes quiet sends no change, so its problems read again well inside the 90 s it takes to count as quiet. */
	const STALE_CHECK_MS = 30_000;
	const DAY_MS = 24 * 3600_000;
	/** Reads a condition is judged from note when they began, so an acknowledgement made after cannot be judged gone. */
	const timed = <T,>(load: (now: number) => Promise<T>) => {
		const at = Date.now();
		return load(at).then((data) => ({ at, data }));
	};
	// Timed like the condition reads: the out-of-date alert's absence is judged from this read too.
	const catalog = createResource((scope) => timed(() => listCatalog(scope)), ['snapshot', 'runs']);
	const catalogNodes = $derived(catalog.data?.data);
	/** The catalog's out-of-date nodes: changed since their last build, and behind an upstream built after them. */
	const staleKeys = $derived.by(() => {
		const nodes = catalogNodes ?? [];
		const keys = (reason: string) => nodes.filter((n) => n.stale?.some((r) => r.reason === reason)).map((n) => n.key);
		return { changed: keys('changed'), behind: keys('behind') };
	});
	const staleCount = $derived(new Set([...staleKeys.changed, ...staleKeys.behind]).size);
	const checks = createResource(listChecks, ['snapshot', 'runs']);
	const runs = createResource(readRecentRuns, ['runs']);
	const runAcks = createResource(readRunAcknowledgements, ['runs']);
	const conditions = createResource(readConditionAcknowledgements, ['runs', 'location_health', 'ticks', 'snapshot']);
	const problems = createResource((scope) => timed((at) => listProblems(scope, at)), ['location_health', 'ticks', 'snapshot'], { everyMs: STALE_CHECK_MS });
	const lost = createResource((scope) => timed(() => listLostRuns(scope)), ['runs']);
	const triggers = createResource((scope) => timed(() => listTriggers(scope)), ['ticks', 'snapshot']);
	const snapshots = createResource(listSnapshots, ['snapshot']);

	const reads = [runs, runAcks, conditions, problems, lost, triggers, catalog];
	const error = $derived(reads.find((r) => r.error)?.error ?? null);
	const loaded = $derived(reads.every((r) => r.data !== undefined));
	const items = $derived(
		loaded
			? attentionItems(
					{
						runs: runs.data!,
						runAcks: runAcks.data!,
						problems: problems.data!.data,
						lost: lost.data!.data,
						triggers: triggers.data!.data,
						stale: staleKeys,
						acknowledgements: conditions.data!.acknowledgements
					},
					now.value
				)
			: []
	);
	const viewed = $derived(attentionViews(items, now.value));
	const staleListed = $derived(items.some((item) => item.kind === 'stale_models' && !acknowledgementOf(item)));

	// Acknowledged or undone here, and saved, while the reads come back: the item moves at once.
	let settling = $state<ReadonlyMap<string, boolean>>(new Map());
	const isHandled = (item: AttentionItem, key: string) => settling.get(key) ?? !!acknowledgementOf(item);
	const issues = $derived(viewed.filter(({ item, view }) => !isHandled(item, view.key)));
	const handled = $derived(viewed.filter(({ item, view }) => isHandled(item, view.key)));
	$effect(() => {
		void conditions.data;
		void runAcks.data;
		untrack(() => {
			if (settling.size) settling = new Map();
		});
	});

	const snoozeSeconds = $derived(conditions.data ? conditions.data.snoozeSeconds : 86_400);
	const ACK_HELP = $derived({
		run: 'Hide this from the attention list for everyone viewing this target. It stays under Acknowledged, where anyone can undo it.',
		condition: `Hide this from the attention list for everyone viewing this target, until it changes: it gets worse, or clears and comes back${snoozeSeconds === null ? '' : `, or after ${snoozeWords(snoozeSeconds)}`}. It stays under Acknowledged, where anyone can undo it.`
	});
	const handledLabel = (until: string | null | undefined) =>
		until === undefined ? 'for good' : until === null ? 'hidden until it changes' : `hidden until it changes, or until ${formatStamp(until).slice(5, 16)}`;
	const acknowledgedLine = (item: AttentionItem) => {
		const ack = acknowledgementOf(item) ?? { by: 'you', at: new Date(now.value).toISOString(), until: 'acknowledged' in item ? undefined : snoozeSeconds === null ? null : new Date(now.value + snoozeSeconds * 1000).toISOString() };
		return `Acknowledged by ${ack.by} · ${formatAgo(ack.at, now.value)} · ${handledLabel('acknowledged' in item ? undefined : ack.until)}`;
	};
	const canAck = () => place.can('view');

	let acknowledging = $state<string | null>(null);
	let acknowledgeError = $state<string | null>(null);
	/** Acknowledges an item, or undoes that: a run by its ID, a condition as it looks now. */
	async function acknowledge(item: AttentionItem, key: string, acknowledged: boolean) {
		const scope = place.scope;
		if (!scope || acknowledging) return;
		acknowledging = key;
		acknowledgeError = null;
		try {
			if ('acknowledged' in item) await acknowledgeRun(scope, item.run.id, acknowledged);
			else await acknowledgeCondition(scope, item.condition.key, item.condition.shape, acknowledged);
		} catch (e) {
			acknowledgeError = e instanceof Error ? e.message : String(e);
			return;
		} finally {
			acknowledging = null;
		}
		settling = new Map([...settling, [key, acknowledged]]);
		if ('acknowledged' in item) runAcks.refresh();
		else conditions.refresh();
	}

	// An acknowledged condition that cleared is withdrawn, so if it comes back it shows as new. Only from reads that
	// all succeeded, for conditions this target sees in full, acknowledged before those reads began. Every viewer
	// sends the same event, which the server applies once.
	const withdrawn = new Set<string>();
	$effect(() => {
		const scope = place.scope;
		if (!scope || !loaded || error) return;
		const since = Math.min(problems.data!.at, lost.data!.at, triggers.data!.at, catalog.data!.at);
		const present = presentConditions(items);
		const due = clearedAcknowledgements(present, conditions.data!.acknowledgements, (key) => visibleCondition(key, locationKey(scope))).filter((a) => Date.parse(a.at) < since);
		untrack(() => {
			for (const ack of due) {
				const eventId = clearedWithdrawalId(ack);
				if (withdrawn.has(eventId)) continue;
				withdrawn.add(eventId);
				void acknowledgeCondition(scope, ack.key, ack.shape, false, { eventId, reason: CLEARED_REASON, withdraws: ack.eventId }).catch(() => withdrawn.delete(eventId));
			}
		});
	});

	const healthTone = $derived(
		issues.some((i) => i.view.tone === 'error')
			? 'var(--sb-error)'
			: issues.some((i) => i.view.tone === 'warning')
				? 'var(--sb-warning)'
				: issues.some((i) => i.view.tone === 'stale')
					? 'var(--sb-stale)'
					: 'var(--muted-foreground)'
	);
	const topLevel = $derived((runs.data ?? []).filter((r) => !r.parentRunId));
	const latest = $derived(topLevel.find((r) => r.endedAt) ?? null);
	const latestText = $derived(latest ? `Last run ${runStatusLabel[latest.status].toLowerCase()} ${formatAgo(latest.endedAt ?? undefined, now.value)}` : 'No runs yet');
	const day = $derived(topLevel.filter((r) => now.value - Date.parse(r.queuedAt) <= DAY_MS));
	const runs24h = $derived({
		total: day.length,
		success: day.filter((r) => r.status === 'success').length,
		warn: day.filter((r) => r.status === 'warn').length,
		failed: day.filter((r) => r.status === 'failed' || r.status === 'blocked').length,
		active: day.filter((r) => ['queued', 'launched', 'running', 'unresponsive'].includes(r.status)).length
	});
	const finished = $derived(runs24h.success + runs24h.warn + runs24h.failed);
	const successRate = $derived(finished ? Math.round(((runs24h.success + runs24h.warn) / finished) * 100) : null);
	const assets = $derived((catalogNodes ?? []).filter((n) => n.kind === 'asset').length);
	/** Assets the deploys of the last 7 days added that are still deployed, and removed that are gone; republishing one counts it once. */
	const week = $derived.by(() => {
		const recent = (snapshots.data ?? []).filter((s) => now.value - Date.parse(s.publishedAt) <= 7 * DAY_MS).flatMap((s) => s.nodes.filter((n) => n.key.startsWith('asset:')));
		const deployed = new Set((catalogNodes ?? []).map((n) => n.key));
		const keys = (op: string) => new Set(recent.filter((n) => n.op === op).map((n) => n.key));
		return { added: [...keys('added')].filter((k) => deployed.has(k)).length, removed: [...keys('removed')].filter((k) => !deployed.has(k)).length };
	});
	const checkCounts = $derived.by(() => {
		const all = checks.data ?? [];
		const outcome = (o: string) => all.filter((c) => c.latest?.outcome === o).length;
		return { total: all.length, passing: outcome('pass'), warning: outcome('warn'), failing: outcome('fail') + outcome('error') };
	});
	const FAILING_CHECKS_HREF = '/checks?outcome=failing';
	const folders = $derived.by<FolderRows | null>(() => {
		const nodes = catalogNodes;
		if (!nodes?.length) return null;
		const { groups, by, byKey } = buildGroups(nodes);
		const capped = cappedFolders(groups, by === 'Folder' ? undefined : groups.length);
		const links = new Map(capped.rows.map(({ group }) => [group, { select: [] as string[], exclude: [] as string[] }]));
		for (const n of nodes) {
			const group = byKey.get(n.key)!;
			links.get(group)?.select.push(n.key);
			// Selecting every input also selects the check, even when it belongs to another group.
			if (n.kind !== 'check') continue;
			const parent = byKey.get(n.upstream[0]);
			if (parent && parent !== group && n.upstream.every((key) => byKey.get(key) === parent)) links.get(parent)?.exclude.push(n.key);
		}
		const rows = capped.rows.map((g) => {
			const { select, exclude } = links.get(g.group)!;
			const query = new URLSearchParams({ select: select.join(' ') });
			if (exclude.length) query.set('exclude', exclude.join(' '));
			return { ...g, href: `/catalog?${query}` };
		});
		return { ...capped, by, rows, allHref: '/catalog?view=folders' };
	});
	const deployRows = $derived(recentDeployRows(snapshots.data ?? []));

</script>

<Topbar title="Overview" subject={place.current?.name} />

<OverviewView
	{error}
	partial={null}
	pending={!loaded && !error}
	{to}
	now={now.value}
	name={place.current?.name ?? ''}
	{loaded}
	{issues}
	{handled}
	{healthTone}
	{latestText}
	latestHref={latest ? `/runs/${latest.id}` : null}
	{canAck}
	ackHelp={(item) => ('acknowledged' in item ? ACK_HELP.run : ACK_HELP.condition)}
	lapsedOf={(item) => ('condition' in item ? item.condition.lapsed : null)}
	{acknowledgedLine}
	{acknowledging}
	{acknowledgeError}
	onacknowledge={acknowledge}
	metricColumns={4}
	{folders}
	{deployRows}
	changeLine={(change) => nodeChangeGroups(change.nodes).map((g) => `${g.count} ${g.op} ${g.noun}`).join(', ')}
	timeline={readTimeline}
>
	{#snippet facts()}
		<div class="health-facts">
			<!-- The out-of-date alert already counts these. -->
			{#if staleKeys.changed.length && !staleListed}<span><i class="status-dot stale"></i><b>{staleKeys.changed.length}</b> changed</span>{/if}
			{#if staleKeys.behind.length && !staleListed}<span><i class="status-dot behind"></i><b>{staleKeys.behind.length}</b> behind</span>{/if}
			{#if checkCounts.failing}<a class="fact-link" href={to(FAILING_CHECKS_HREF)}><i class="status-dot error"></i><b>{checkCounts.failing}</b> failing {noun(checkCounts.failing, 'check')}</a>{/if}
		</div>
	{/snippet}
	{#snippet metrics()}
		<div class="metric">
			<span class="metric-label">Assets</span>
			<div><strong>{assets}</strong><small>deployed</small></div>
			<span class:success-note={week.added > 0}>{week.added || week.removed ? `+${week.added} / −${week.removed} this week` : 'No changes this week'}</span>
		</div>
		<div class="metric">
			<span class="metric-label">Runs · 24h</span>
			<div><strong>{runs24h.total}</strong><small>{successRate === null ? 'none finished' : `${successRate}% succeeded`}</small></div>
			<span class:warning-note={runs24h.failed > 0}>{runs24h.failed} failed · {runs24h.active} active</span>
		</div>
		<div class="metric">
			<span class="metric-label">Checks passing</span>
			<div><strong>{checkCounts.passing}</strong><small>of {checkCounts.total}</small></div>
			<span class:warning-note={checkCounts.warning + checkCounts.failing > 0}>{#if checkCounts.failing}<a class="metric-link" href={to(FAILING_CHECKS_HREF)}>{checkCounts.failing} failing</a>{:else}0 failing{/if} · {checkCounts.warning} warning</span>
		</div>
		<div class="metric">
			<span class="metric-label">Stale</span>
			<div><strong class="stale-value">{staleCount}</strong><small>nodes</small></div>
			<span>{staleKeys.changed.length} changed · {staleKeys.behind.length} behind</span>
		</div>
	{/snippet}
</OverviewView>
