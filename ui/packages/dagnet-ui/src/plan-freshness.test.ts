import { describe, expect, it } from 'vitest';
import { freshnessOf } from './plan-freshness';

const NOW = Date.parse('2026-12-26T09:00:00Z');

describe('plan freshness', () => {
	it("gives a synced copy's age and counts what only the run can tell", () => {
		const shown = freshnessOf({ syncedAt: '2026-12-26T08:35:00Z', unknownUntilRun: ['retention', 'source freshness'] }, NOW);
		expect({ label: shown.label, unknown: shown.unknown?.label, says: shown.unknown?.title.startsWith("The synced copy can't tell: retention, source freshness.") }).toEqual({
			label: 'As of 25m ago',
			unknown: '2 unknown until run',
			says: true
		});
	});

	it('says a copy some tables have not synced to yet is not fully synced, with no age', () => {
		const shown = freshnessOf({ syncedAt: null, unknownUntilRun: [] }, NOW);
		expect({ label: shown.label, unknown: shown.unknown, explains: shown.title.includes('miss one') }).toEqual({ label: 'Copy not fully synced', unknown: null, explains: true });
	});

	it('marks a preview planned against the warehouse as live, with nothing unknown', () => {
		expect(freshnessOf(null, NOW)).toEqual({ label: 'Live', title: 'Planned against the live warehouse.', unknown: null });
	});
});
