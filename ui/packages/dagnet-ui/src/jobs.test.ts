import { toTick } from './ticks';
import { describe, expect, it } from 'vitest';
import { onFailureText, overlapPlain, ownerChip, jobConcurrencyLimitText, selectionTokens } from './jobs';

describe('selectionTokens', () => {
	it('splits on whitespace and separates the method prefix', () => {
		expect(selectionTokens('tag:orders  source:shop__customers')).toEqual([
			{ token: 'tag:orders', prefix: 'tag:', name: 'orders' },
			{ token: 'source:shop__customers', prefix: 'source:', name: 'shop__customers' }
		]);
	});

	it('keeps graph operators with the prefix and leaves bare names and paths whole', () => {
		expect(selectionTokens('+tag:inventory+ orders_daily models/orders')).toEqual([
			{ token: '+tag:inventory+', prefix: '+tag:', name: 'inventory+' },
			{ token: 'orders_daily', prefix: '', name: 'orders_daily' },
			{ token: 'models/orders', prefix: '', name: 'models/orders' }
		]);
	});

	it('returns nothing for an empty or missing selection', () => {
		expect(selectionTokens('')).toEqual([]);
		expect(selectionTokens(null)).toEqual([]);
	});

	it('gives each comma-joined selector its own chip', () => {
		expect(selectionTokens('tag:orders,tag:daily_orders customers').map((t) => t.token)).toEqual(['tag:orders', 'tag:daily_orders', 'customers']);
	});
});

describe('ownerChip', () => {
	it('uses the name part of an email', () => {
		const chip = ownerChip('jane.doe@example.com');
		expect(chip).toMatchObject({ initials: 'JD', name: 'Jane Doe', full: 'jane.doe@example.com' });
	});

	it('takes the first two letters of a single-word name', () => {
		expect(ownerChip('orders@example.com')).toMatchObject({ kind: 'person', initials: 'OR', name: 'Orders' });
	});

	it('shows an owner that is not an email as a team, without initials', () => {
		expect(ownerChip('team:orders')).toMatchObject({ kind: 'team', initials: null, name: 'orders', full: 'team:orders' });
		expect(ownerChip('inventory-team')).toMatchObject({ kind: 'team', initials: null, name: 'inventory-team' });
	});

	it('gives the same colour to the same person', () => {
		expect(ownerChip('jane.doe@example.com')?.colour).toBe(ownerChip('jane.doe@example.org')?.colour);
		expect(ownerChip('jane.doe@example.com')?.colour).toMatch(/^#[0-9a-f]{6}$/);
	});

	it('is null when there is no owner', () => {
		expect(ownerChip(null)).toBeNull();
		expect(ownerChip('  ')).toBeNull();
	});
});

describe('a job’s policies in words', () => {
	it('words a retry policy beside its Retries key', () => {
		expect(onFailureText({ retries: 2, retryDelaySeconds: 300 })).toBe('2 × 5 min');
		expect(onFailureText({ retries: 1, retryDelaySeconds: 900 })).toBe('1 × 15 min');
		expect(onFailureText({ retries: 3, retryDelaySeconds: 0 })).toBe('3 × immediate');
	});

	it('names what a job triggered while it runs does', () => {
		expect(overlapPlain).toEqual({ queue: 'Queue', skip: 'Skip' });
	});
});

describe('toTick', () => {
	it('reports lateness, catch-up windows and the run a skipped tick yielded to', () => {
		const tick = toTick({ tick_id: 'k1', trigger_id: 't-daily', epoch: 1, scheduled_for: '2026-11-07T06:00:00Z', evaluated_at: '2026-11-07T06:02:30Z', outcome: 'requested', run_id: 'r-new' });
		expect([tick.lateBySeconds, tick.activeRunId]).toEqual([150, null]);
		expect([tick.catchUp, tick.missed]).toEqual([false, null]);
		const caughtUp = toTick({ tick_id: 'k3', trigger_id: 't-daily', epoch: 2, scheduled_for: '2026-11-07T09:00:00Z', evaluated_at: '2026-11-07T09:00:40Z', outcome: 'requested', run_id: 'r-late', missed_count: 3, first_missed_at: '2026-11-07T07:00:00Z', last_missed_at: '2026-11-07T08:00:00Z' });
		expect([caughtUp.catchUp, caughtUp.missed]).toEqual([true, { count: 3, firstAt: '2026-11-07T07:00:00Z', lastAt: '2026-11-07T08:00:00Z' }]);
		const skipped = toTick({ tick_id: 'k2', trigger_id: 't-daily', epoch: 1, scheduled_for: '2026-11-07T07:00:00Z', evaluated_at: '2026-11-07T07:00:01Z', outcome: 'skipped', active_run_id: 'r-busy' });
		expect([skipped.outcome, skipped.runId, skipped.activeRunId]).toEqual(['skipped', null, 'r-busy']);
	});
});

describe('concurrency in plain words', () => {
	const use = { jobConcurrencyLimit: 'supplier_api', amount: 1, limit: 2, cap: null, serverLimit: 2, clamped: false, sharedWith: ['orders_refresh'] };

	it('states a job concurrency limit the job takes against the limit on this server, with what shares it', () => {
		expect(jobConcurrencyLimitText(use)).toEqual({ text: 'supplier_api: takes 1 of 2', detail: null, clamped: false, shared: ['orders_refresh'], more: 0 });
	});

	it('names only the first few jobs sharing a limit', () => {
		const text = jobConcurrencyLimitText({ ...use, sharedWith: ['a', 'b', 'c', 'd', 'e'] });
		expect(text.shared).toEqual(['a', 'b', 'c']);
		expect(text.more).toBe(2);
	});

	it('says when this server lowered the job concurrency limit, and takes all slots when the job asks for more', () => {
		expect(jobConcurrencyLimitText({ ...use, limit: 3, cap: 2 }).detail).toBe('capped on this server; the project allows 3');
		const clamped = jobConcurrencyLimitText({ jobConcurrencyLimit: 'warehouse_heavy', amount: 3, limit: 3, cap: 1, serverLimit: 1, clamped: true, sharedWith: [] });
		expect(clamped.clamped).toBe(true);
		expect(`${clamped.text} (${clamped.detail})`).toBe('Uses all slots for warehouse_heavy on this server (capped at 1; the project asks for 3)');
	});
});
