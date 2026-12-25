// What needs attention on Overview, worked out from what `dgn server` reports: runs that failed or stopped
// reporting, live problems, lost runs holding nodes, and triggers whose newest tick failed. A run is acknowledged for good;
// the others are conditions, acknowledged until they change (see attention-conditions).
import { boundedShape, conditionState, eventCondition, type AttentionAcknowledgement, type AttentionCondition, type FoundCondition } from '@sqlstack/dagnet-ui/attention-conditions';
import type { AttentionTone, AttentionView } from '@sqlstack/dagnet-ui/overview';
import type { Problem } from '@sqlstack/dagnet-ui/problems';
import type { LostRunBlock } from '@sqlstack/dagnet-ui/queue';
import { failureLine } from '@sqlstack/dagnet-ui/run-failure';
import { runStatusLabel } from '@sqlstack/dagnet-ui/run-status';
import type { Run } from '@sqlstack/dagnet-ui/runs';
import type { Trigger } from '@sqlstack/dagnet-ui/triggers';
import { plural } from '@sqlstack/ui-kit/counts';
import { formatAgo } from '@sqlstack/ui-kit/time';

/** Who acknowledged a run, and when. */
export type RunAcknowledgement = { by: string; at: string };

export type AttentionItem =
	| { kind: 'run_problem'; run: Run; acknowledged: RunAcknowledgement | null }
	| { kind: 'run_unresponsive'; run: Run; acknowledged: RunAcknowledgement | null }
	| { kind: 'problem'; problem: Problem; condition: AttentionCondition }
	| { kind: 'lost_runs'; blocks: LostRunBlock[]; condition: AttentionCondition }
	/** A running trigger whose newest tick failed; it leaves the list with the next good tick. */
	| { kind: 'trigger_failing'; trigger: Trigger & { lastTick: NonNullable<Trigger['lastTick']> }; condition: AttentionCondition }
	/** Built nodes whose definition changed since, or that an upstream was built after; it grows worse as either count grows. */
	| { kind: 'stale_models'; changed: string[]; behind: string[]; condition: AttentionCondition };

/** What a problem is, as an alert's title names it. */
const PROBLEM_TITLE: Record<Problem['kind'], string> = {
	scheduler_no_leader: 'Scheduler stopped',
	location_broken: 'Location not checking in',
	location_failing: 'Location refusing work',
	event_forwarding_failed: 'Event forwarding failing',
	tick_overdue: 'Schedules late',
	calendar_horizon_low: 'Calendar running out of dates',
	trigger_skipped: 'Trigger skipped',
	sensor_rechecked: 'Sensor checked again from scratch',
	calendar_times_dropped: 'Calendar times dropped',
	unreadable_event_skipped: 'Stored event skipped'
};

/** How far back a failed run still needs attention. */
export const FAILED_WINDOW_MS = 24 * 3600_000;
const FAILED = new Set(['failed', 'blocked']);

const problemCondition = (p: Problem): FoundCondition =>
	eventCondition({ kind: p.kind, severity: p.severity, place: p.locationKey ?? '', subject: null, members: p.members, occurrence: p.members ? null : p.occurredAt });
const lostCondition = (blocks: readonly LostRunBlock[]): FoundCondition => {
	const runs = [...new Set(blocks.map((b) => b.runId))].sort();
	return { key: 'lost_runs', noun: 'lost run', shape: boundedShape({ members: runs }) };
};
const staleCondition = (changed: readonly string[], behind: readonly string[]): FoundCondition => ({
	key: 'stale_models',
	noun: 'node',
	shape: { counts: { changed: new Set(changed).size, behind: new Set(behind).size } }
});
/** How many out-of-date nodes the alert names before it counts the rest. */
const STALE_NAMES_SHOWN = 3;
const shortName = (key: string) => key.slice(key.indexOf(':') + 1);
const andList = (parts: string[]) => (parts.length < 2 ? parts.join('') : `${parts.slice(0, -1).join(', ')} and ${parts[parts.length - 1]}`);

/** What the out-of-date alert says: how many changed and how many more are behind, naming the first few. */
export function staleSentence(changed: readonly string[], behind: readonly string[]): string {
	const changedSet = new Set(changed);
	const onlyBehind = new Set(behind.filter((key) => !changedSet.has(key))).size;
	const all = [...new Set([...changed, ...behind])].map(shortName);
	const parts = [
		changedSet.size ? `${changedSet.size} changed since ${changedSet.size === 1 ? 'its' : 'their'} last build` : '',
		onlyBehind ? `${onlyBehind}${changedSet.size ? ' more' : ''} ${onlyBehind === 1 ? 'is' : 'are'} behind an upstream rebuild` : ''
	].filter(Boolean);
	const counts = parts.join(', and ');
	if (all.length <= STALE_NAMES_SHOWN) return `${counts}: ${andList(all)}.`;
	return `${counts}. Including ${all.slice(0, STALE_NAMES_SHOWN).join(', ')} and ${all.length - STALE_NAMES_SHOWN} more.`;
}

/** Held until the trigger's ticks succeed again, which clears it; each further failed tick is the same condition. */
const triggerCondition = (t: Trigger): FoundCondition => ({ key: `trigger:${t.id}`, noun: 'failed tick', shape: {} });

/** The items `dgn server`'s reads hold, each condition with its acknowledgement. Top-level runs only. */
export function attentionItems(
	reads: {
		runs: readonly Run[];
		runAcks: ReadonlyMap<string, RunAcknowledgement>;
		problems: readonly Problem[];
		lost: readonly LostRunBlock[];
		triggers: readonly Trigger[];
		/** The catalog's changed and behind nodes. */
		stale: { changed: string[]; behind: string[] };
		acknowledgements: readonly AttentionAcknowledgement[];
	},
	now: number
): AttentionItem[] {
	const items: AttentionItem[] = [];
	for (const run of reads.runs) {
		if (run.parentRunId) continue;
		const acknowledged = reads.runAcks.get(run.id) ?? null;
		if (FAILED.has(run.status) && now - Date.parse(run.endedAt ?? run.queuedAt) <= FAILED_WINDOW_MS) items.push({ kind: 'run_problem', run, acknowledged });
		else if (run.status === 'unresponsive') items.push({ kind: 'run_unresponsive', run, acknowledged });
	}
	for (const problem of reads.problems) items.push({ kind: 'problem', problem, condition: conditionState(problemCondition(problem), reads.acknowledgements, now) });
	if (reads.lost.length) items.push({ kind: 'lost_runs', blocks: [...reads.lost], condition: conditionState(lostCondition(reads.lost), reads.acknowledgements, now) });
	for (const trigger of reads.triggers) {
		const tick = trigger.lastTick;
		if (trigger.state !== 'running' || tick?.outcome !== 'failed') continue;
		items.push({ kind: 'trigger_failing', trigger: { ...trigger, lastTick: tick }, condition: conditionState(triggerCondition(trigger), reads.acknowledgements, now) });
	}
	const { changed, behind } = reads.stale;
	if (changed.length || behind.length) items.push({ kind: 'stale_models', changed, behind, condition: conditionState(staleCondition(changed, behind), reads.acknowledgements, now) });
	return items;
}

/** The condition keys `items` hold, which a cleared acknowledgement is judged against. */
export const presentConditions = (items: readonly AttentionItem[]) => new Set(items.flatMap((i) => ('condition' in i ? [i.condition.key] : [])));

/**
 * Whether this Overview sees a condition in full, so its absence means it cleared: the server-wide scheduler and
 * this target's own problems, its lost runs, its out-of-date nodes and its triggers. Other targets' problems reach only those who may view
 * them, so their absence here says nothing.
 */
export const visibleCondition = (key: string, locationKey: string) =>
	key === 'lost_runs' || key === 'stale_models' || key.startsWith('trigger:') || key.startsWith('event:scheduler_no_leader::') || new RegExp(`^event:[a-z_]+:${locationKey.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}:`).test(key);

/** Whether an item is acknowledged now: a run by its own mark, a condition while its acknowledgement holds. */
export function acknowledgementOf(item: AttentionItem): { by: string; at: string; until?: string | null } | null {
	if ('acknowledged' in item) return item.acknowledged;
	return item.condition.acknowledged;
}

const runName = (run: Run) => run.jobKey ?? 'Ad-hoc run';

/** An item as an alert. */
export function attentionView(item: AttentionItem, now: number): AttentionView {
	switch (item.kind) {
		case 'run_problem':
			return {
				key: `run:${item.run.id}`,
				tone: 'error',
				title: `${runName(item.run)} ${runStatusLabel[item.run.status].toLowerCase()}`,
				detail: (item.run.failure && failureLine(item.run.failure)) || item.run.statusReason || 'a node or check failed',
				since: formatAgo(item.run.endedAt ?? item.run.queuedAt, now),
				href: `/runs/${item.run.id}`,
				action: 'View run',
				consequences: []
			};
		case 'run_unresponsive':
			return {
				key: `unresponsive:${item.run.id}`,
				tone: 'warning',
				title: `${runName(item.run)} is unresponsive`,
				detail: item.run.statusReason ?? 'Its worker stopped reporting.',
				since: formatAgo(item.run.startedAt ?? item.run.queuedAt, now),
				href: `/runs/${item.run.id}`,
				action: 'View run',
				consequences: []
			};
		case 'problem': {
			const p = item.problem;
			return {
				key: `event:${p.id}`,
				tone: p.severity === 'critical' ? 'error' : 'warning',
				title: PROBLEM_TITLE[p.kind],
				detail: p.message,
				since: formatAgo(p.occurredAt, now),
				href: p.locationKey ? `/locations/${p.locationKey.slice(0, p.locationKey.indexOf(':'))}` : '/status',
				action: p.locationKey ? 'View location' : 'View server status',
				consequences: []
			};
		}
		case 'lost_runs': {
			const runs = new Set(item.blocks.map((b) => b.runId)).size;
			const nodes = new Set(item.blocks.flatMap((b) => b.nodeKeys)).size;
			return {
				key: 'lost_runs',
				tone: 'warning',
				title: `${plural(runs, 'lost run')} ${runs === 1 ? 'holds' : 'hold'} nodes`,
				detail: `${plural(nodes, 'node')} other runs wait for stay held until a person confirms the run stopped, or the hold times out.`,
				since: formatAgo(item.blocks.reduce((a, b) => (a < b.lostAt ? a : b.lostAt), item.blocks[0].lostAt), now),
				href: '/maintenance',
				action: 'View claims',
				consequences: []
			};
		}
		case 'stale_models': {
			const all = new Set([...item.changed, ...item.behind]).size;
			return {
				key: 'stale',
				tone: 'stale',
				title: `${plural(all, 'node')} out of date`,
				detail: staleSentence(item.changed, item.behind),
				since: '',
				href: '/catalog?stale=1',
				action: 'View in catalog',
				consequences: []
			};
		}
		case 'trigger_failing': {
			const t = item.trigger;
			const what = t.type === 'sensor' ? 'Sensor' : 'Schedule';
			return {
				key: `trigger:${t.id}`,
				tone: 'error',
				title: `${what} ${t.name} is failing`,
				detail: `Its newest tick failed${t.jobKey ? `, so ${t.jobKey} did not start` : ''}.`,
				since: formatAgo(t.lastTick.evaluatedAt ?? t.lastTick.scheduledFor, now),
				href: `/triggers/${t.id}`,
				action: `View ${what.toLowerCase()}`,
				consequences: []
			};
		}
	}
}

/** Error first, then warnings, stale and info. */
const rank = (tone: AttentionTone) => ({ error: 0, warning: 1, stale: 2, info: 3 })[tone];

/** The items as alerts, a problem that stops runs first, then errors, warnings and notes. */
export function attentionViews(items: readonly AttentionItem[], now: number): { item: AttentionItem; view: AttentionView }[] {
	const stops = (item: AttentionItem) => (item.kind === 'problem' && item.problem.stopsRuns ? 0 : 1);
	return items.map((item) => ({ item, view: attentionView(item, now) })).sort((a, b) => stops(a.item) - stops(b.item) || rank(a.view.tone) - rank(b.view.tone));
}
