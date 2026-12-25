import { describe, expect, it } from 'vitest';
import {
	acknowledgementOf,
	boundedKey,
	boundedShape,
	clearedAcknowledgements,
	clearedWithdrawalId,
	conditionState,
	eventCondition,
	judgedRead,
	snoozeWords,
	type AttentionAcknowledgement,
	type FoundCondition
} from './attention-conditions';

const now = Date.parse('2026-11-18T12:00:00Z');
const iso = (hoursFromNow: number) => new Date(now + hoursFromNow * 3_600_000).toISOString();
const counted = (changed: number, behind: number): FoundCondition => ({ key: 'stale_models', noun: 'node', shape: { counts: { changed, behind } } });
const late = (members: string[], severity = 'warning') => eventCondition({ kind: 'tick_overdue', severity, place: 'loc-1:dev', subject: null, members });
const outage = (occurrence: string, severity = 'critical') => eventCondition({ kind: 'scheduler_no_leader', severity, place: '', subject: null, occurrence });
/** The acknowledgement of `found` as it looks now, made `hoursAgo` ago. */
const acknowledged = (found: FoundCondition, hoursAgo = 1): AttentionAcknowledgement => ({ eventId: `ack-${found.key}-${hoursAgo}`, key: found.key, shape: found.shape, by: 'ada', at: iso(-hoursAgo), until: iso(24 - hoursAgo) });
const stateOf = (found: FoundCondition, acks: AttentionAcknowledgement[], at = now) => {
	const state = conditionState(found, acks, at);
	return { acknowledged: !!state.acknowledged, lapsed: state.lapsed?.reason ?? null };
};

describe('acknowledging a condition until it changes', () => {
	it('holds while the condition is the same or better', () => {
		const ack = acknowledged(counted(2, 3));
		expect(stateOf(counted(2, 3), [ack])).toEqual({ acknowledged: true, lapsed: null });
		expect(stateOf(counted(1, 0), [ack])).toEqual({ acknowledged: true, lapsed: null });
	});

	it('comes back, saying why, when it gets worse', () => {
		expect(stateOf(counted(2, 5), [acknowledged(counted(2, 3))])).toEqual({ acknowledged: false, lapsed: '2 more nodes behind since it was acknowledged' });
		expect(stateOf(late(['t-1'], 'critical'), [acknowledged(late(['t-1']))]).lapsed).toBe('it became more severe');
	});

	it('comes back when it resolved and recurred, or after its snooze', () => {
		expect(stateOf(outage('lease-2'), [acknowledged(outage('lease-1'))]).lapsed).toBe('it resolved and came back');
		expect(stateOf(outage('lease-1'), [acknowledged(outage('lease-1'))]).acknowledged).toBe(true);
		expect(stateOf(counted(2, 3), [acknowledged(counted(2, 3), 25)]).lapsed).toBe('the time it was acknowledged for ended');
	});

	it('never lapses on time without a time limit', () => {
		const ack = { ...acknowledged(counted(2, 3), 1000), until: null };
		expect(stateOf(counted(2, 3), [ack])).toEqual({ acknowledged: true, lapsed: null });
		expect(stateOf(counted(2, 4), [ack]).lapsed).toBe('1 more node behind since it was acknowledged');
	});

	it('is unacknowledged, with nothing lapsed, when no acknowledgement names it', () => {
		expect(stateOf(counted(2, 3), [acknowledged(late(['t-1']))])).toEqual({ acknowledged: false, lapsed: null });
	});
});

describe('server problems', () => {
	it('keys a problem by its kind, place and subject', () => {
		expect(late(['t-1']).key).toBe('event:tick_overdue:loc-1:dev:');
		expect(outage('x').key).toBe('event:scheduler_no_leader::');
	});

	it('comes back when a grouped problem holds another member, worded by what its members are', () => {
		expect(stateOf(late(['t-1', 't-2']), [acknowledged(late(['t-1']))]).lapsed).toBe('1 more schedule late since it was acknowledged');
		expect(stateOf(late(['t-1']), [acknowledged(late(['t-1']))]).acknowledged).toBe(true);
	});

	it('comes back when a member is replaced by a new one, though the count stays', () => {
		expect(stateOf(late(['t-2']), [acknowledged(late(['t-1']))]).lapsed).toBe('1 new schedule since it was acknowledged');
	});
});

describe('the server’s limits', () => {
	it('cuts a long key between characters, never inside one', () => {
		const key = boundedKey(`event:tick_overdue:loc:${'🦆'.repeat(300)}`);
		expect(Array.from(key).length).toBeLessThanOrEqual(256);
		expect(key).not.toMatch(/[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/);
	});

	it('keeps keys distinct for distinct long subjects, and short ones as they are', () => {
		expect(boundedKey('a'.repeat(300))).not.toBe(boundedKey('b'.repeat(300)));
		expect(boundedKey('event:tick_overdue:loc-1:x')).toBe('event:tick_overdue:loc-1:x');
	});

	it('keeps shapes under 8 KiB, comparing by counts when members would not fit', () => {
		expect(boundedShape({ counts: { warn: 80 }, members: Array.from({ length: 80 }, (_, i) => `s${i}`) })).toEqual({ counts: { warn: 80 } });
		const wide = boundedShape({ counts: { warn: 50 }, members: Array.from({ length: 50 }, (_, i) => `${'x'.repeat(240)}_${i}`) });
		expect(wide).toEqual({ counts: { warn: 50 } });
		expect(boundedShape({ counts: { warn: 2 }, members: ['a', 'b'] })).toEqual({ counts: { warn: 2 }, members: ['a', 'b'] });
	});
});

describe('acknowledgements of conditions that cleared', () => {
	const ack = (key: string): AttentionAcknowledgement => ({ eventId: `ack-${key}`, key, shape: {}, by: 'ada', at: iso(-2), until: iso(22) });

	it('lists one the read can see and no longer finds, never one it cannot see', () => {
		const acks = [ack('lost_runs'), ack('event:location_broken:loc-2:prod:'), ack('event:scheduler_no_leader::')];
		const see = (key: string) => !key.startsWith('event:location_broken:loc-2');
		expect(clearedAcknowledgements(new Set(['event:scheduler_no_leader::']), acks, see)).toEqual([ack('lost_runs')]);
	});

	it('withdraws each acknowledgement with one event ID every viewer agrees on', () => {
		const id = clearedWithdrawalId(ack('lost_runs'));
		expect(id).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-8[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
		expect(clearedWithdrawalId(ack('lost_runs'))).toBe(id);
		expect(clearedWithdrawalId({ ...ack('lost_runs'), eventId: 'a-later-acknowledgement' })).not.toBe(id);
	});

	it('judges only the page’s own latest read, for the target now selected, shown and not failed', () => {
		const a = { readId: 'read-a' };
		const readA = { overview: a, readId: 'read-a', scopeKey: 'loc-1:dev', nodesSettled: true };
		expect(judgedRead(readA, { shown: { ...a }, scopeKey: 'loc-1:dev', failed: false })).toBe(readA);
		expect(judgedRead(readA, { shown: a, scopeKey: 'loc-2:dev', failed: false })).toBeNull();
		expect(judgedRead({ ...readA, readId: 'read-a2' }, { shown: a, scopeKey: 'loc-1:dev', failed: false })).toBeNull();
		expect(judgedRead(readA, { shown: a, scopeKey: 'loc-1:dev', failed: true })).toBeNull();
		expect(judgedRead(null, { shown: a, scopeKey: 'loc-1:dev', failed: false })).toBeNull();
	});
});

describe('the configured snooze', () => {
	it('is worded in plain units', () => {
		expect([86_400, 5_400, 129_600, 1, 172_800].map(snoozeWords)).toEqual(['1 day', '1 hour and 30 minutes', '1 day and 12 hours', '1 second', '2 days']);
	});
});

describe('whether an item is acknowledged', () => {
	it('takes a run by its own mark and a condition only while its acknowledgement holds', () => {
		const run = { acknowledged: { by: 'ada', at: iso(-2) } };
		const held = { condition: conditionState(counted(2, 3), [acknowledged(counted(2, 3))], now) };
		const lapsed = { condition: conditionState(counted(4, 3), [acknowledged(counted(2, 3))], now) };
		expect(acknowledgementOf(run)).toEqual({ by: 'ada', at: iso(-2) });
		expect(acknowledgementOf(held)).toEqual({ by: 'ada', at: iso(-1), until: iso(23) });
		expect(acknowledgementOf(lapsed)).toBeNull();
		expect(acknowledgementOf({ acknowledged: null })).toBeNull();
	});
});
