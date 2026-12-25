import { describe, expect, it } from 'vitest';
import { timingRows, timingTitle, type PlanTimings } from './plan-timings';

const timings: PlanTimings = {
	total_seconds: 10,
	steps: [
		{ name: 'Writing the plan', seconds: 0.8 },
		{ name: 'Other', seconds: 0.4 },
		{ name: 'Reading state', seconds: 3.1 },
		{ name: 'Detecting changes', seconds: 1.75 }
	],
	planned_from: 'live'
};

describe('plan timings', () => {
	it('lists the steps longest first, Other last, each with its share of the total', () => {
		expect(timingRows(timings).map((r) => [r.name, r.seconds, r.percent])).toEqual([
			['Reading state', '3.1', '31%'],
			['Detecting changes', '1.8', '18%'],
			['Writing the plan', '0.8', '8%'],
			['Other', '0.4', '4%']
		]);
	});

	it('labels a kept plan by its age instead of a planning time', () => {
		const now = Date.parse('2026-01-02T03:10:05Z');
		expect([timingTitle(timings, now), timingTitle({ ...timings, reused_from: '2026-01-02T03:04:05Z' }, now)]).toEqual(['Planned in 10.0 s', 'Reused plan from 6m ago']);
	});
});
