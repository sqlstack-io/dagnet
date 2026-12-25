import { describe, expect, it } from 'vitest';
import type { RunEventLevel, RunNode } from '../runs';
import { skipCauses } from '../run-drawers/skips';
import { inTimeOrder, runLog, type LogBudget, type LogEvent, type LogLine, type LogPart, type RunLog } from './log';

// A neutral app's log: each event a line named by its type, a node's line its status, its skip and how many events
// it took in; `step_*` events report a step of a node's work by their `step`, and a check naming a failed step's
// `step` stands for that step's line.
type Event = LogEvent & { level: RunEventLevel; step?: string | null };
const { logParts } = runLog<Event, RunNode, LogLine, null>({
	work: null,
	printed: {},
	lineOf: (e) => ({ id: e.id, runId: e.runId, at: e.occurredAt, nodeKey: e.nodeKey, level: e.level, category: 'run', text: e.type, title: e.type, tone: '', stream: null, pinned: false }),
	nodeLine: (n, events, skip, at) => ({ id: `node-${n.runId}-${n.nodeKey}`, runId: n.runId, at, nodeKey: n.nodeKey, level: n.status === 'failed' ? 'error' : 'info', category: 'nodes', text: [n.nodeKey, n.status, skip, `${events.length} events`].filter(Boolean).join(' · '), title: n.status, tone: '', stream: null, pinned: false, node: n }),
	stepOf: (e) => (e.type.startsWith('step_') ? (e.step ?? null) : undefined),
	stepFailed: (e) => e.type === 'step_failed',
	covers: (e) => (e.type === 'check_failed' ? (e.step ?? null) : null)
});

type Log = RunLog<Event, null>;
type Part = LogPart<Event, RunNode, LogLine>;
const event = (id: string, at: string, extra: Partial<Event> = {}): Event => ({ id, runId: 'run', type: 'node_started', occurredAt: at, nodeKey: null, level: 'info', ...extra });
const node = (nodeKey: string, extra: Partial<RunNode> = {}) => ({ runId: 'run', nodeKey, status: 'success', startedAt: null, endedAt: null, skippedBecauseOf: null, ...extra }) as RunNode;
/** A log's rows as plain values. */
const words = (parts: LogLine[][]) => JSON.parse(JSON.stringify(parts));

describe('the run log in parts', () => {
	it('keeps the part of every run the update did not move, and reads the parts back in time order', () => {
		const a = node('asset:a', { runId: 'job_a', startedAt: '2026-11-30T10:00:00Z' });
		const b = node('asset:b', { runId: 'job_b', startedAt: '2026-11-30T10:00:01Z' });
		const c = node('asset:c', { runId: 'job_c', startedAt: '2026-11-30T10:00:03Z', status: 'skipped', endedAt: null });
		const startedB = event('s', '2026-11-30T09:59:59Z', { runId: 'job_b', type: 'queued' });
		const held = new Map<string, Part>();
		const why = (text: string) => (n: RunNode) => (n.status === 'skipped' ? text : null);
		const logs = (...events: Event[]): Log[] => ['job_a', 'job_b', 'job_c'].map((id) => ({ id, events: events.filter((e) => e.runId === id), logs: [], output: [] }));
		const before = logParts(logs(startedB), { nodes: [a, b, c], skipCause: why('skipped: x failed') }, held);
		// job_b logs another line and job_c's skip reason changes; job_a is as it was.
		const checkB = event('k', '2026-11-30T10:00:02Z', { runId: 'job_b', type: 'unresponsive' });
		const after = logParts(logs(startedB, checkB), { nodes: [a, b, c], skipCause: why('skipped: y failed') }, held);
		const part = (parts: LogLine[][], runId: string) => parts.find((p) => p[0]?.runId === runId);
		expect(['job_a', 'job_b', 'job_c'].map((r) => part(after, r) === part(before, r))).toEqual([true, false, false]);
		expect(inTimeOrder(after).map((e) => e.at)).toEqual(['2026-11-30T09:59:59Z', '2026-11-30T10:00:00Z', '2026-11-30T10:00:01Z', '2026-11-30T10:00:02Z', '2026-11-30T10:00:03Z']);
		expect(inTimeOrder(after).find((e) => e.nodeKey === 'asset:c')!.text).toContain('skipped: y failed');
		// A run that is gone takes its part with it.
		logParts([], { nodes: [a], skipCause: why('') }, held);
		expect([...held.keys()]).toEqual(['job_a']);
	});

	it('orders lines of equal times as the nodes and runs now stand, not as they were first read', () => {
		const at = '2026-11-30T10:00:05Z';
		const a = node('asset:a', { runId: 'job_a', status: 'skipped', endedAt: at });
		const b = node('asset:b', { runId: 'job_a', status: 'skipped', endedAt: at });
		const c = node('asset:c', { runId: 'job_b', startedAt: at });
		const why = () => 'skipped: x failed';
		// job_b's first event comes before job_a's, so its line leads the lines of equal times.
		const logs: Log[] = [
			{ id: 'job_a', events: [event('qa', '2026-11-30T10:00:03Z', { runId: 'job_a', type: 'queued' })], logs: [], output: [] },
			{ id: 'job_b', events: [event('qb', '2026-11-30T10:00:01Z', { runId: 'job_b', type: 'queued' })], logs: [], output: [] }
		];
		const held = new Map<string, Part>();
		logParts(logs, { nodes: [a, b, c], skipCause: why }, held);
		const keys = (parts: LogLine[][]) => inTimeOrder(parts).filter((e) => e.at === at).map((e) => e.nodeKey);
		expect(keys(logParts(logs, { nodes: [b, a, c], skipCause: why }, held))).toEqual(['asset:c', 'asset:b', 'asset:a']);
		expect(keys(logParts(logs, { nodes: [b, a, c], skipCause: why }, new Map()))).toEqual(['asset:c', 'asset:b', 'asset:a']);
	});

	it("shows a failed step no node took as its own line until a check stands for it, then only the check", () => {
		const failed = event('f', '2026-11-30T10:00:01Z', { type: 'step_failed', step: 'load' });
		const check = event('c', '2026-11-30T10:00:02Z', { type: 'check_failed', step: 'load', level: 'error' });
		const logs = (...events: Event[]): Log[] => [{ id: 'run', events, logs: [], output: [] }];
		const texts = (parts: LogLine[][]) => inTimeOrder(parts).map((l) => l.text);
		const held = new Map<string, Part>();
		expect(texts(logParts(logs(failed), { nodes: [], skipCause: () => null }, held))).toEqual(['step_failed']);
		expect(texts(logParts(logs(failed, check), { nodes: [], skipCause: () => null }, held))).toEqual(['check_failed']);
		expect(texts(logParts(logs(failed, check), { nodes: [], skipCause: () => null }, new Map()))).toEqual(['check_failed']);
	});

	it('brings each part up to date as a live run moves, as building it afresh would', () => {
		// A run as it streams: events and printed lines added, nodes moving, failing and skipped, and a job taking the
		// group's own rows. After each update every part holds what a part built from nothing holds.
		let seed = 7;
		const rnd = () => ((seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) >>> 8) / 2 ** 24;
		const pick = <T>(xs: readonly T[]): T => xs[Math.floor(rnd() * xs.length)];
		const time = (s: number) => new Date(Date.UTC(2026, 10, 30, 10, 0, s)).toISOString();
		const runs = ['group', 'job_a', 'job_b'];
		const logs = new Map(runs.map((id) => [id, { id, events: [event(`l-${id}`, time(0), { runId: id, type: 'launched' })], logs: [] as Event[], output: [] as Log['output'][number][] }]));
		let nodes = Array.from({ length: 16 }, (_, i) => node(`asset:n${i}`, { runId: i < 10 ? 'group' : 'job_a', status: 'pending' }));
		// A lineage over the nodes, replaced now and then as a page reads it again.
		const lineage = () => nodes.flatMap((n, i) => (i > 0 && rnd() < 0.5 ? [{ from: nodes[Math.floor(rnd() * i)].nodeKey, to: n.nodeKey }] : []));
		let edges = lineage();
		const held = new Map<string, Part>();
		// The same run read a slice at a time, one run's worth per update: once every run is in, it holds the same.
		const sliced = new Map<string, Part>();
		let slicedRuns = 0;
		let lines = 0;
		for (let step = 1; step <= 300; step++) {
			const r = rnd();
			const runId = pick(runs);
			const keys = nodes.filter((n) => n.runId === runId).map((n) => n.nodeKey);
			if (r < 0.35) {
				const type = pick(['node_started', 'node_finished', 'step_started', 'step_failed', 'node_log', 'invocation_started', 'queued', 'check_failed'] as const);
				const log = logs.get(runId)!;
				// A check stands for a step that failed in its run, so it often takes back a line already shown.
				const failed = log.events.filter((f) => f.type === 'step_failed').map((f) => f.step!);
				const stepKey = type === 'check_failed' && failed.length ? pick(failed) : `s${Math.floor(rnd() * 12)}`;
				const nodeKey = type !== 'check_failed' && keys.length && rnd() < 0.7 ? pick(keys) : rnd() < 0.5 ? null : 'asset:elsewhere';
				const e = event(`e${step}`, time(step + Math.floor(rnd() * 3)), { runId, nodeKey, type, level: rnd() < 0.2 ? 'error' : 'info', step: type.startsWith('step_') || type === 'check_failed' ? stepKey : undefined });
				if (type === 'node_log') log.logs = [...log.logs, e];
				else log.events.push(e);
			} else if (r < 0.65 && nodes.length) {
				const i = Math.floor(rnd() * nodes.length);
				const status = pick(['running', 'success', 'failed', 'skipped', 'not_run'] as const);
				const cause = pick(nodes);
				const skippedBecauseOf = status === 'skipped' ? { nodeKey: cause.nodeKey, runId: cause.runId, jobKey: cause.runId } : null;
				// Nodes often start at the same time, as a batch does.
				nodes = nodes.map((n, j) => (j === i ? { ...n, status, skippedBecauseOf, startedAt: time(Math.floor(step / 25)), endedAt: status === 'running' ? null : time(step + 1) } : n));
			} else if (r < 0.68) {
				// A run's nodes read whole again, in another order than they came in.
				const own = nodes.filter((n) => n.runId === runId).reverse();
				nodes = [...nodes.filter((n) => n.runId !== runId), ...own];
			} else if (r < 0.72) {
				// A job starts and takes one of the group's own rows.
				const own = nodes.filter((n) => n.runId === 'group');
				if (own.length) {
					const moved = pick(own);
					const rest = nodes.filter((n) => n !== moved);
					nodes = [...rest.filter((n) => n.runId !== 'job_b'), ...rest.filter((n) => n.runId === 'job_b'), { ...moved, runId: 'job_b' }];
				}
			} else if (r < 0.9) {
				logs.get(runId)!.output.push({ runId, invocationId: 'i', stream: pick(['stdout', 'stderr'] as const), at: time(step), text: `line ${step}`, error: rnd() < 0.05 });
			} else edges = lineage();
			const read = () => runs.map((id) => ({ ...logs.get(id)! }));
			// The page's own skip reasons, which name a skipped node's parents and its cause as they stand.
			const skipCause = skipCauses(nodes, edges);
			const live = logParts(read(), { nodes, skipCause, edges }, held);
			const whole = words(logParts(read(), { nodes, skipCause, edges }, new Map()));
			expect(words(live), `step ${step}`).toEqual(whole);
			lines = Math.max(lines, inTimeOrder(live).length);
			const budget: LogBudget = { nodes: 1, left: false };
			const slice = logParts(read(), { nodes, skipCause, edges }, sliced, budget);
			if (budget.left) expect(slice.length, `step ${step}`).toBeLessThan(whole.length);
			else expect(words(slice), `step ${step}`).toEqual(whole);
			slicedRuns = Math.max(slicedRuns, slice.length);
		}
		expect(slicedRuns, 'the sliced read took in every run').toBe(runs.length);
		expect(lines, 'the log grew').toBeGreaterThan(100);
	});
});
