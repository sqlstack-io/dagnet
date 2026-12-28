import { describe, expect, it, vi } from 'vitest';
import type { RunEventPhase, RunNode } from '../runs';
import { preparing, preparingSpan, type PreparingEvent, type StepNames } from './preparing';

// A neutral host: its own step names, and a summary that says the phase, its count and its time.
const STEP_NAMES: Record<string, StepNames> = {
	fetched: ['fetch', 'fetched', 'fetching'],
	prepared_environment: ['prepare environment', 'prepared environment', 'preparing environment'],
	planned: ['plan', 'planned', 'planning'],
	started_execution: ['start', 'started', 'starting']
};
const summary = (p: RunEventPhase) => [p.phase, p.count === null ? null : `${p.count} assets`, p.durationMs === null ? null : `${p.durationMs / 1000} s`].filter(Boolean).join(' · ');
const { preparation, preparations } = preparing({ stepNames: STEP_NAMES, phaseSummary: summary });

const phase = (name: string, durationMs: number | null = null, count: number | null = null) => ({ phase: { phase: name, durationMs, count, name: null, detail: null } });
const event = (type: string, at: string, extra: Partial<PreparingEvent> = {}, runId = 'run'): PreparingEvent => ({ runId, type, occurredAt: at, ...extra });
const node = (startedAt: string | null, runId = 'run') => ({ runId, nodeKey: 'asset:orders', startedAt }) as RunNode;
const at = (s: number) => `2026-11-23T10:00:${String(s).padStart(2, '0')}Z`;

describe('preparing span', () => {
	const events = [event('launched', at(0)), event('invocation_phase', at(9), phase('fetched', 4100, 12))];

	it("runs from the task process's launch to the first node's start, with its steps", () => {
		const now = vi.fn(() => 0);
		expect(preparingSpan(preparation(events, 'run', [node(at(17)), node(at(20)), node(null)])!, now)).toEqual({
			start: Date.parse(at(0)),
			end: Date.parse(at(17)),
			live: false,
			steps: ['fetched · 12 assets · 4.1 s'],
			timed: [{ start: Date.parse('2026-11-23T10:00:04.9Z'), end: Date.parse(at(9)), label: 'fetched · 12 assets · 4.1 s' }],
			parts: [{ start: Date.parse('2026-11-23T10:00:04.9Z'), end: Date.parse(at(9)), name: 'fetch', done: 'fetched', label: 'fetched · 12 assets · 4.1 s' }],
			under: null
		});
		// Once a node started, the span is fixed: a tick doesn't read the clock for it.
		expect(now).not.toHaveBeenCalled();
	});

	it('names the step started last and not yet finished, as a row that grows to now', () => {
		const span = (...steps: PreparingEvent[]) => preparingSpan(preparation([event('launched', at(0)), ...steps], 'run', [])!, () => Date.parse(at(30)));
		const fetched = [event('invocation_phase_started', at(1), phase('fetched')), event('invocation_phase', at(5), phase('fetched'))];
		const preparingEnv = span(...fetched, event('invocation_phase_started', at(6), phase('prepared_environment')));
		expect([preparingEnv.under, preparingEnv.parts.map((p) => [p.name, p.start, p.end])]).toEqual([
			'preparing environment',
			[
				['fetch', Date.parse(at(5)), Date.parse(at(5))],
				['preparing environment', Date.parse(at(6)), Date.parse(at(30))]
			]
		]);
		// A step inside planning: once it finishes, planning is still under way.
		const planning = span(...fetched, event('invocation_phase_started', at(6), phase('planned')), event('invocation_phase_started', at(7), phase('prepared_environment')), event('invocation_phase', at(9), phase('prepared_environment')));
		expect(planning.under).toBe('planning');
		// A finished plan leaves nothing under way, even a step started and never finished.
		expect(span(...fetched, event('invocation_phase_started', at(6), phase('prepared_environment')), event('invocation_phase_started', at(7), phase('planned')), event('invocation_phase', at(9), phase('planned'))).under).toBeNull();
		// Every step started has finished, or the task process reports only finished steps: none is under way.
		expect([span(...fetched).under, span(event('invocation_phase', at(5), phase('fetched'))).under]).toEqual([null, null]);
		// A run that ended while a step was open is no longer preparing.
		expect(span(event('invocation_phase_started', at(6), phase('prepared_environment')), event('terminated', at(8))).under).toBeNull();
	});

	it("draws each timed step back from its event to its start, within the task process's launch", () => {
		const steps = preparation(
			[
				event('launched', at(0)),
				event('invocation_phase', at(2), phase('fetched', 3500)),
				event('invocation_phase', at(3), phase('started_execution', null, 4)),
				event('invocation_phase', at(8), phase('planned', 1000, 3)),
				// Stamped by a task process clock behind the server's: it ends before the launch, so it has no span to draw.
				event('invocation_phase', '2026-11-23T09:59:59Z', phase('checked_cache', 500))
			],
			'run',
			[]
		)!;
		// Every step has a row of its own, in the order reported; a step the host doesn't name is named after its phase.
		expect(steps.parts.map((s) => [s.name, s.done, s.start, s.end])).toEqual([
			['fetch', 'fetched', Date.parse(at(0)), Date.parse(at(2))],
			['start', 'started', Date.parse(at(3)), Date.parse(at(3))],
			['plan', 'planned', Date.parse(at(7)), Date.parse(at(8))],
			['checked cache', 'checked cache', Date.parse(at(0)), Date.parse(at(0))]
		]);
		// A step without a duration is a moment, not a segment; one longer than the time since launch starts at the launch; one ending before it is dropped.
		expect(steps.timed.map((s) => [s.start, s.end])).toEqual([
			[Date.parse(at(0)), Date.parse(at(2))],
			[Date.parse(at(7)), Date.parse(at(8))]
		]);
	});

	it('runs to now while the task process still prepares, and is absent before it launches', () => {
		const now = Date.parse(at(12));
		expect(preparingSpan(preparation(events, 'run', [node(null)])!, () => now)).toMatchObject({ end: now, live: true });
		expect(preparation([], 'run', [])).toBeNull();
	});

	it("gives each job run of a group its own preparation, from its own events and nodes", () => {
		const all = [event('launched', at(0), {}, 'a'), event('launched', at(4), {}, 'b'), event('invocation_phase', at(6), phase('fetched', 1000), 'b')];
		const byRun = preparations(all, [node(at(3), 'a'), node(at(9), 'b')], new Set(['a', 'b', 'c']));
		expect([...byRun.keys()].sort()).toEqual(['a', 'b']);
		expect([byRun.get('a')!.firstStart, byRun.get('a')!.steps, byRun.get('b')!.firstStart, byRun.get('b')!.steps]).toEqual([Date.parse(at(3)), [], Date.parse(at(9)), ['fetched · 1 s']]);
	});
});
