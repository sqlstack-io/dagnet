import { describe, expect, it } from 'vitest';
import { staleReasons, staleStatus, type StaleNode, type StaleState } from './staleness';

const at = (minute: number) => `2026-11-09T10:${String(minute).padStart(2, '0')}:00Z`;

const nodes: StaleNode[] = [
	{ key: 'asset:customers', depends_on: [], definition_hash: 'c1' },
	{ key: 'asset:products', depends_on: [], definition_hash: 'p1' },
	{ key: 'asset:orders', depends_on: ['asset:customers', 'asset:products'], definition_hash: 'o2' },
	{ key: 'asset:revenue', depends_on: ['asset:orders'], definition_hash: 'r1' },
	{ key: 'asset:inventory', depends_on: ['asset:products'], definition_hash: 'i1' },
	{ key: 'check:stocked', depends_on: ['asset:inventory'], definition_hash: 'k1' },
	{ key: 'asset:refunds', depends_on: ['asset:customers'], definition_hash: 'f2' },
	{ key: 'asset:ledger', depends_on: ['asset:refunds'], definition_hash: 'l1' },
	{ key: 'asset:returns', depends_on: ['asset:orders'], definition_hash: 'n1' },
	{ key: 'asset:legacy', depends_on: [], definition_hash: 'g2' }
];

const states: Record<string, StaleState> = {
	'asset:customers': { status: 'success', ended_at: at(1), definition_hash: 'c1' },
	// A failed build is no newer data downstream.
	'asset:products': { status: 'failed', ended_at: at(9), definition_hash: 'p1' },
	'asset:orders': { status: 'success', ended_at: at(2), definition_hash: 'o1' },
	'asset:revenue': { status: 'success', ended_at: at(2), definition_hash: 'r1' },
	'asset:inventory': { status: 'success', ended_at: at(4), definition_hash: 'i1' },
	'check:stocked': { status: 'success', ended_at: at(3), definition_hash: 'k1' },
	'asset:refunds': { status: 'warn', ended_at: at(5), definition_hash: 'f1' },
	'asset:ledger': { status: 'success', ended_at: at(3), definition_hash: 'l1' },
	// Built in a snapshot that no longer names it: its definition is unknown, so not changed.
	'asset:legacy': { status: 'success', ended_at: at(1), definition_hash: null }
};

describe('staleReasons', () => {
	const reasons = staleReasons(nodes, states);
	const kinds = (key: string) => reasons.get(key)?.map((r) => (r.reason === 'behind' ? `behind:${r.upstream.join('+')}` : r.reason));

	it('marks a node whose last build ran another definition as changed, since that build', () => {
		expect(kinds('asset:orders')).toEqual(['changed']);
		expect(reasons.get('asset:orders')?.[0]).toMatchObject({ change: 'definition', since: at(2) });
	});

	it('marks a node behind each successful upstream that ended after it, not one that failed or ended with it', () => {
		expect(kinds('check:stocked')).toEqual(['behind:asset:inventory']);
		expect(kinds('asset:inventory')).toEqual([]);
		expect(kinds('asset:revenue')).toEqual([]);
	});

	it('keeps both reasons, and changed outranks behind', () => {
		expect(kinds('asset:refunds')).toEqual(['changed']);
		expect(kinds('asset:ledger')).toEqual(['behind:asset:refunds']);
		expect(staleStatus([...reasons.get('asset:refunds')!, ...reasons.get('asset:ledger')!])).toBe('changed');
		expect(staleStatus(reasons.get('asset:ledger')!)).toBe('behind');
		expect(staleStatus([])).toBe('current');
	});

	it('leaves a node with no successful build out, and an unknown definition current', () => {
		expect(reasons.has('asset:returns')).toBe(false);
		expect(reasons.has('asset:products')).toBe(false);
		expect(kinds('asset:legacy')).toEqual([]);
	});
});
