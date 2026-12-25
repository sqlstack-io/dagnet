// Ongoing conditions on the Overview's attention list, and whether an acknowledgement still holds. A run is
// acknowledged for good; a condition only until it changes: it gets worse, it resolves and comes back, or the
// acknowledgement's snooze ends. The server stores each acknowledgement with the condition's shape when it was
// acknowledged; a product says what each of its conditions' shape is, and this module what counts as worse.
// Shapes hold kinds, subjects, severities and counts, never message text, which can hold relative times
// ("12 minutes ago"). Pure.

import { plural } from '@sqlstack/ui-kit/counts';

/** What a condition looks like, as the server stores it with an acknowledgement and later states are compared with. */
export type ConditionShape = {
	/** Counts that make it worse when they grow, such as changed and behind nodes. */
	counts?: Record<string, number>;
	/** Members that make it worse when a new one appears, such as `<source>:<status>`. */
	members?: string[];
	/** Severity, least first; a higher one is worse. */
	severity?: number;
	/** Which occurrence it is: a different one means it resolved and came back. */
	occurrence?: string;
};

/** A stored acknowledgement of a condition. `until` is null without a time limit. */
export type AttentionAcknowledgement = { eventId: string; key: string; shape: ConditionShape; by: string; at: string; until: string | null };

/** A withdrawal the Overview makes itself: its event ID, why, and the acknowledgement event it withdraws. */
export type AutomaticWithdrawal = { eventId: string; reason: string; withdraws: string };

/** An ongoing condition on the attention list, acknowledged until it changes. */
export type AttentionCondition = {
	/** Its kind and subject, stable while it lasts, such as `stale_sources`. */
	key: string;
	shape: ConditionShape;
	/** Holds until the condition gets worse, resolves and comes back, or `until` passes (null: no time limit). */
	acknowledged: { by: string; at: string; until: string | null } | null;
	/** Why an acknowledgement no longer holds, while the condition is back on the list. */
	lapsed: { reason: string; by: string; at: string } | null;
};

/** A condition's key and shape, and what its members are called. */
export type FoundCondition = { key: string; shape: ConditionShape; noun: string };

/** Members kept in a shape; beyond this a condition is compared by its counts only, to keep the stored shape small. */
const MAX_MEMBERS = 50;
const SEVERITY: Record<string, number> = { info: 0, warning: 1, critical: 2, warn: 1, error: 2 };

/** How a count that grew is worded: `3 more schedules late since it was acknowledged`. */
const COUNT_LABEL: Record<string, string> = {
	changed: 'changed',
	behind: 'behind',
	warn: 'late',
	error: 'past their error threshold',
	tick_overdue: 'late',
	calendar_horizon_low: 'running out of dates',
	trigger_skipped: 'skipped',
	sensor_rechecked: 'checked again from scratch',
	calendar_times_dropped: 'dropping pending times',
	unreadable_event_skipped: 'skipped'
};
/** What a server problem's members are called. */
const NOUNS: Record<string, string> = {
	tick_overdue: 'schedule',
	calendar_horizon_low: 'calendar',
	trigger_skipped: 'trigger',
	sensor_rechecked: 'sensor',
	calendar_times_dropped: 'calendar',
	unreadable_event_skipped: 'stored event'
};

/** The server keeps keys to 256 characters; a longer one is cut, with a hash of the whole to keep it distinct. */
export const MAX_KEY_CHARS = 256;
export function boundedKey(key: string): string {
	// The server counts characters (code points), so a key is measured and cut by them, never mid-pair.
	const points = Array.from(key);
	if (points.length <= MAX_KEY_CHARS) return key;
	// FNV-1a, 32 bits, twice with different seeds: deterministic and enough to tell keys of one target apart.
	const fnv = (seed: number) => {
		let h = seed;
		for (let i = 0; i < key.length; i++) h = Math.imul(h ^ key.charCodeAt(i), 0x01000193) >>> 0;
		return h.toString(16).padStart(8, '0');
	};
	return `${points.slice(0, MAX_KEY_CHARS - 18).join('')}#${fnv(0x811c9dc5)}${fnv(0x050c5d1f)}`;
}

/** The server keeps shapes to 8 KiB; members are left out beyond MAX_MEMBERS or this many bytes, comparing by counts. */
const MAX_SHAPE_BYTES = 6 * 1024;
export function boundedShape(shape: ConditionShape): ConditionShape {
	if (!shape.members) return shape;
	const fits = shape.members.length <= MAX_MEMBERS && new TextEncoder().encode(JSON.stringify(shape)).length <= MAX_SHAPE_BYTES;
	if (fits) return shape;
	const { members: _, ...rest } = shape;
	return rest;
}

/**
 * A server problem's condition. `place` names its location target (empty for a server-wide one) and `subject`
 * what it is about; a grouped problem (late schedules, low calendars) gets worse as it holds more members, and
 * one with a fixed ID (a stopped scheduler, a broken location) is told apart by its `occurrence`.
 */
export function eventCondition(event: { kind: string; severity: string; place: string; subject: string | null; members?: readonly string[]; occurrence?: string | null }): FoundCondition {
	const severity = SEVERITY[event.severity] ?? 0;
	const key = boundedKey(`event:${event.kind}:${event.place}:${event.subject ?? ''}`);
	if (event.members) return { key, noun: NOUNS[event.kind] ?? 'event', shape: boundedShape({ severity, counts: { [event.kind]: event.members.length }, members: [...event.members] }) };
	return { key, noun: 'event', shape: { severity, ...(event.occurrence ? { occurrence: event.occurrence } : {}) } };
}

/** Why an acknowledgement no longer holds at `now`, or null while it does. */
export function lapseOf(stored: ConditionShape, current: ConditionShape, until: string | null, now: number, noun: string): string | null {
	if (stored.occurrence !== undefined && current.occurrence !== undefined && stored.occurrence !== current.occurrence) return 'it resolved and came back';
	if ((current.severity ?? 0) > (stored.severity ?? 0)) return 'it became more severe';
	for (const [name, count] of Object.entries(current.counts ?? {})) {
		const more = count - (stored.counts?.[name] ?? 0);
		if (more > 0) return `${plural(more, `more ${noun}`)} ${COUNT_LABEL[name] ?? name} since it was acknowledged`;
	}
	if (stored.members && current.members) {
		const added = current.members.filter((m) => !stored.members!.includes(m)).length;
		if (added) return `${plural(added, `new ${noun}`)} since it was acknowledged`;
	}
	if (until !== null && now >= Date.parse(until)) return 'the time it was acknowledged for ended';
	return null;
}

/** A condition with its acknowledgement: held while the acknowledgement does, and otherwise saying why it lapsed. */
export function conditionState(found: FoundCondition, acknowledgements: readonly AttentionAcknowledgement[], now: number): AttentionCondition {
	const ack = acknowledgements.find((a) => a.key === found.key);
	const reason = ack ? lapseOf(ack.shape, found.shape, ack.until, now, found.noun) : null;
	return {
		key: found.key,
		shape: found.shape,
		acknowledged: ack && !reason ? { by: ack.by, at: ack.at, until: ack.until } : null,
		lapsed: ack && reason ? { reason, by: ack.by, at: ack.at } : null
	};
}

/**
 * Whether an item is acknowledged now: a run by its own mark, a condition while its acknowledgement holds. `until`
 * is absent for a run, acknowledged for good, and null for a condition without a time limit.
 */
export function acknowledgementOf(
	item: { acknowledged: { by: string; at: string } | null } | { condition?: AttentionCondition | null }
): { by: string; at: string; until?: string | null } | null {
	if ('acknowledged' in item) return item.acknowledged;
	return item.condition?.acknowledged ?? null;
}

/**
 * Acknowledged conditions no longer `present`, among those this read can `see`; a condition it can't see is never
 * judged gone. Runs are acknowledged for good and have no condition, so never appear.
 */
export function clearedAcknowledgements(present: ReadonlySet<string>, acknowledgements: readonly AttentionAcknowledgement[], see: (key: string) => boolean): AttentionAcknowledgement[] {
	return acknowledgements.filter((a) => see(a.key) && !present.has(a.key));
}

/** A snooze in words, such as `24 hours` or `1 day and 12 hours`. */
export function snoozeWords(seconds: number): string {
	const parts = [
		[Math.floor(seconds / 86_400), 'day'],
		[Math.floor((seconds % 86_400) / 3_600), 'hour'],
		[Math.floor((seconds % 3_600) / 60), 'minute'],
		[seconds % 60, 'second']
	] as const;
	const words = parts.filter(([n]) => n > 0).map(([n, unit]) => plural(n, unit));
	return words.length > 1 ? `${words.slice(0, -1).join(', ')} and ${words.at(-1)}` : (words[0] ?? '0 seconds');
}

/**
 * An Overview read as the page made it: its own ID (the page holds data in a proxy, so the read is told
 * apart by ID, not identity), for which scope, and whether node state had settled when it began.
 */
export type JudgedRead<T> = { overview: T; readId: string; scopeKey: string; nodesSettled: boolean };

/**
 * The read whose cleared acknowledgements may be withdrawn, or null: only the page's own latest read, while
 * it is what is shown, for the scope now selected, and not after a failed reload. Shown data that came from
 * elsewhere (remembered from an earlier visit, or still the previous target's) is never judged.
 */
export function judgedRead<T>(read: JudgedRead<T> | null, now: { shown: { readId?: string } | null; scopeKey: string | null; failed: boolean }): JudgedRead<T> | null {
	if (!read || now.failed || now.shown?.readId !== read.readId || now.scopeKey !== read.scopeKey) return null;
	return read;
}

/** What the audit log says of a withdrawal made because the condition cleared. */
export const CLEARED_REASON = 'automatic: the condition cleared';

/**
 * The event ID of withdrawing `ack` because its condition cleared: the same for every viewer, so the
 * server applies it once however many Overviews notice. A new acknowledgement gets a new one.
 */
export function clearedWithdrawalId(ack: Pick<AttentionAcknowledgement, 'eventId'>): string {
	const text = `${ack.eventId}\ncleared`;
	// FNV-1a, 32 bits, with four seeds: 128 deterministic bits, shaped as a UUID (version 8, variant 10).
	const hash = (seed: number) => {
		let h = seed;
		for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193) >>> 0;
		return h.toString(16).padStart(8, '0');
	};
	const hex = [0x811c9dc5, 0x050c5d1f, 0x2d358dcc, 0x7a1f3e91].map(hash).join('');
	const variant = ((parseInt(hex[16], 16) & 0x3) | 0x8).toString(16);
	return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-8${hex.slice(13, 16)}-${variant}${hex.slice(17, 20)}-${hex.slice(20, 32)}`;
}
