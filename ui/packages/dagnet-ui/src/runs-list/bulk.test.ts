import { describe, expect, it } from 'vitest';
import type { RunRow } from '../runs';
import { eligible, eligibleIds, missingFor } from './bulk';

const row = (id: string, status: string, failures = 0, cancelRequestedAt: string | null = null) => ({ run: { id, status }, rerunFromFailureCount: failures, cancelRequestedAt }) as unknown as RunRow;
const holds = (...held: string[]) => (c: string) => held.includes(c);

describe('which selected runs a bulk action applies to', () => {
	const rows = [row('running', 'running'), row('asked', 'running', 0, '2026-12-01T00:00:00Z'), row('failed', 'failed', 2), row('cancelled', 'cancelled', 1), row('done', 'success')];

	it('cancels only runs still going that nobody asked to stop yet', () => {
		expect(eligibleIds('cancel', rows, holds('run.cancel'))).toEqual(['running']);
	});

	it('reruns only finished runs, and from failure only those with something left to run', () => {
		expect(eligibleIds('rerun', rows, holds('run.rerun'))).toEqual(['failed', 'cancelled', 'done']);
		expect(eligibleIds('from_failure', rows, holds('run.adhoc'))).toEqual(['failed', 'cancelled']);
		expect(eligible('from_failure', row('x', 'cancelled', 0))).toBe(false);
	});

	it('applies to none without the permission, naming the one missing', () => {
		expect(missingFor('cancel', holds('run.rerun'))).toBe('run.cancel');
		expect(missingFor('rerun', holds('run.cancel'))).toBe('run.rerun');
		expect([missingFor('rerun', holds('run.rerun')), missingFor('from_failure', holds('run.adhoc'))]).toEqual([null, null]);
		expect(eligibleIds('rerun', rows, holds('run.cancel'))).toEqual([]);
	});

	// A rerun from failure is a plain build, which never rewrites history, so either permission covers it.
	it.each([
		['run.rerun alone', ['run.rerun'], ['rewrote']],
		['run.adhoc alone', ['run.adhoc'], ['rewrote']],
		['neither', ['view'], []]
	] as const)('reruns a run that rewrote history from failure with %s', (_, held, expected) => {
		const rewrote = { ...row('rewrote', 'failed', 1), run: { id: 'rewrote', status: 'failed', rewriteHistory: true } } as unknown as RunRow;
		expect(eligibleIds('from_failure', [rewrote], holds(...held))).toEqual(expected);
	});
});
