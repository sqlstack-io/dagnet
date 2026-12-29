// `dgn server`'s live problems as rows a page lists: a stopped scheduler, each broken or failing location, failing
// forwarding, and late schedules, low calendars, skipped triggers, sensors checked again from scratch, calendars'
// dropped times and skipped stored events, each kind grouped per location target.
import { formatClock, formatStamp } from '@sqlstack/ui-kit/time';
import type { components } from './schema';

type Wire = components['schemas'];
type Named<T> = { [K in keyof T as string extends K ? never : K]: T[K] };
/** The problems read, without the generated schema's empty-record intersection, which no literal satisfies. */
export type PlatformProblemsWire = Named<Wire['PlatformProblems_AssetLocationState_NoExtra']>;

export type Problem = {
	/** Stable across reads while the problem lasts. */
	id: string;
	kind:
		| 'scheduler_no_leader'
		| 'location_broken'
		| 'location_failing'
		| 'event_forwarding_failed'
		| 'tick_overdue'
		| 'calendar_horizon_low'
		| 'trigger_skipped'
		| 'sensor_rechecked'
		| 'calendar_times_dropped'
		| 'unreadable_event_skipped';
	severity: 'critical' | 'warning';
	stopsRuns: boolean;
	occurredAt: string;
	/** Every live problem is open; the location page's list filters on it. */
	active: true;
	/** `location_id:target`, or null for a server-wide problem. */
	locationKey: string | null;
	/** The triggers, or stored events, a grouped row stands for. */
	members?: string[];
	message: string;
};

/** Dropped calendar times a message names before `and N more`. */
const DROPPED_TIMES_NAMED = 10;

const keyOf = (locationId: string, target: string) => `${locationId}:${target}`;
const placeOf = (name: string, target: string) => `${name} · ${target}`;

function tierOf(tier: Wire['ProblemTier']): Pick<Problem, 'severity' | 'stopsRuns'> {
	return tier === 'stops_runs' ? { severity: 'critical', stopsRuns: true } : { severity: 'warning', stopsRuns: false };
}

/** Items grouped by their location target, in the order each target first appears. */
function grouped<T>(items: readonly T[] | undefined, keyFor: (item: T) => string) {
	const groups = new Map<string, T[]>();
	for (const item of items ?? []) {
		const key = keyFor(item);
		const group = groups.get(key);
		if (group) group.push(item);
		else groups.set(key, [item]);
	}
	return groups;
}

export function byPlace<T extends { location_id: string; target: string }>(items: readonly T[] | undefined) {
	return grouped(items, (item) => keyOf(item.location_id, item.target));
}

export function skippedByPlace<T extends { location_id?: string | null; target?: string | null }>(items: readonly T[] | undefined) {
	return grouped(items, (item) => item.location_id && item.target ? keyOf(item.location_id, item.target) : '');
}

export const calendarEnd = (c: Wire['LowCalendar']) => c.horizon_end ?? c.refresh_at;
export function calendarWarning(c: Wire['LowCalendar'], now: number): string {
	return c.horizon_end && Date.parse(c.horizon_end) > now
		? `Calendar running low. Last scheduled time: ${formatStamp(c.horizon_end)}.`
		: 'Calendar out of times. No more runs are scheduled.';
}

export function calendarNotice(c: Wire['CalendarProgress'] | Wire['LowCalendar'], now: number) {
	if (!('generation' in c)) return {
		warning: true, title: calendarWarning(c, now),
		detail: 'Check the calendar and publish the default snapshot with future times.'
	};
	const version = `v${c.generation}`;
	const last = c.horizon_end && Date.parse(c.horizon_end) > now
		? `Last scheduled time: ${formatStamp(c.horizon_end)}.` : 'Out of times.';
	if (c.failure) {
		const remedy: Record<string, string> = {
			unsupported: 'This location cannot renew calendars. Upgrade the location and reconnect it.',
			callback_failed: 'Fix the calendar callback and publish the corrected default snapshot.',
			source_unavailable: 'Restore the published checkout and its environment, then reconnect the location.',
			expired: 'The location did not reply in time. Reconnect the location.',
			calendar_full: 'The calendar is full. Let pending runs start before the next retry.'
		};
		const action = remedy[c.failure] ?? 'The dates were invalid. Fix the callback and publish the corrected default snapshot.';
		const seconds = c.retry_at ? Math.ceil((Date.parse(c.retry_at) - now) / 1000) : 0;
		return { warning: true, title: `Calendar renewal failed for ${version}. ${last}`,
			detail: `${action}${seconds > 0 ? ` Next retry in ${seconds}s.` : ''}` };
	}
	if (c.pending_since) return c.recent_heartbeat
		? { warning: !c.next_due_at, title: `Renewing calendar for ${version}. ${last}`, detail: c.next_due_at ? 'Existing dates still run while the location checks for new times.' : 'The location is checking for new times.' }
		: { warning: true, title: `Waiting for location to renew ${version}. ${last}`, detail: 'Reconnect the location to resume calendar renewal.' };
	const through = formatStamp(c.evaluated_through);
	const renewed = c.renewed_at ? `Last renewed: ${formatStamp(c.renewed_at)}. ` : '';
	return {
		warning: !c.next_due_at,
		title: c.next_due_at ? `Next run: ${formatStamp(c.next_due_at)}. Calendar covers ${version} through ${through}.`
			: `Out of times. No runs scheduled for ${version} through ${through}.`,
		detail: `${renewed}Next renewal: ${formatStamp(c.refresh_at)}.${!c.next_due_at ? ' Keep the location connected to check for new times.' : ''}`
	};
}
export const earliest = <T>(items: T[], at: (item: T) => string) => items.reduce((a, b) => (at(a) <= at(b) ? a : b));
export const membersOf = (items: { trigger_id: string }[]) => [...new Set(items.map((i) => i.trigger_id))].sort();

export function droppedTimes(times: string[]): string {
	const named = times.slice(0, DROPPED_TIMES_NAMED).join(', ');
	return times.length > DROPPED_TIMES_NAMED ? `${named} and ${times.length - DROPPED_TIMES_NAMED} more` : named;
}

function failingMessage(place: string, location: Wire['FailingLocation_AssetLocationState']): string {
	const error = location.error ? `: ${location.error}` : '';
	const serving = location.serving
		? `Serving generation ${location.serving.generation}, published ${formatStamp(location.serving.published_at)}.`
		: 'No snapshot published yet.';
	return `${place} reports a failure${error}. ${serving}`;
}

export function toProblems(problems: PlatformProblemsWire, now: number): Problem[] {
	const rows: Problem[] = [];
	if (!problems.scheduler_leader) {
		rows.push({
			id: 'scheduler',
			kind: 'scheduler_no_leader',
			severity: 'critical',
			stopsRuns: false,
			occurredAt: problems.scheduler_lease_expires_at ?? new Date(now).toISOString(),
			active: true,
			locationKey: null,
			message: 'No server is running the scheduler, so schedules and sensors aren’t starting runs.'
		});
	}
	for (const location of problems.broken_locations) {
		const place = placeOf(location.location_name, location.target);
		rows.push({
			id: `broken:${keyOf(location.location_id, location.target)}`,
			kind: 'location_broken',
			...tierOf(location.tier),
			occurredAt: location.last_seen_at,
			active: true,
			locationKey: keyOf(location.location_id, location.target),
			message: `${place} stopped checking in, so its sensors aren’t being checked.`
		});
	}
	for (const location of problems.failing_locations ?? []) {
		rows.push({
			id: `failing:${keyOf(location.location_id, location.target)}`,
			kind: 'location_failing',
			...tierOf(location.tier),
			occurredAt: location.failed_at,
			active: true,
			locationKey: keyOf(location.location_id, location.target),
			message: failingMessage(placeOf(location.location_name, location.target), location)
		});
	}
	for (const forwarding of problems.failing_forwarding ?? []) {
		rows.push({
			id: `forwarding:${forwarding.name}`,
			kind: 'event_forwarding_failed',
			severity: 'warning',
			stopsRuns: false,
			occurredAt: forwarding.since,
			active: true,
			locationKey: null,
			message: `${forwarding.name} failing since ${formatClock(forwarding.since, now)}: ${forwarding.reason}.`
		});
	}
	for (const [key, ticks] of byPlace(problems.overdue_ticks)) {
		const oldest = earliest(ticks, (t) => t.scheduled_for);
		const place = placeOf(oldest.location_name, oldest.target);
		rows.push({
			id: `late:${key}`,
			kind: 'tick_overdue',
			...tierOf(oldest.tier),
			occurredAt: oldest.scheduled_for,
			members: membersOf(ticks),
			active: true,
			locationKey: key,
			message: ticks.length === 1 ? `${oldest.name} in ${place} is late.` : `${ticks.length} schedules in ${place} are late, starting with ${oldest.name}.`
		});
	}
	for (const [key, calendars] of byPlace(problems.low_calendars)) {
		const soonest = calendars.find(c => !c.horizon_end) ?? earliest(calendars, calendarEnd);
		const place = placeOf(soonest.location_name, soonest.target);
		rows.push({
			id: `calendar:${key}`,
			kind: 'calendar_horizon_low',
			...tierOf(soonest.tier),
			occurredAt: calendarEnd(soonest),
			members: membersOf(calendars),
			active: true,
			locationKey: key,
			message: `${soonest.name} in ${place}: ${calendarWarning(soonest, now)}${calendars.length > 1 ? ` ${calendars.length - 1} more need attention.` : ''}`
		});
	}
	for (const [key, triggers] of byPlace(problems.skipped_triggers)) {
		const first = earliest(triggers, (t) => t.skipped_at);
		const place = placeOf(first.location_name, first.target);
		rows.push({
			id: `skipped:${key}`,
			kind: 'trigger_skipped',
			...tierOf(first.tier),
			occurredAt: first.skipped_at,
			members: membersOf(triggers),
			active: true,
			locationKey: key,
			message:
				triggers.length === 1
					? `${first.name} in ${place}: ${first.reason}.`
					: `${triggers.length} triggers in ${place} need attention, starting with ${first.name}: ${first.reason}.`
		});
	}
	for (const [key, sensors] of byPlace(problems.rechecked_sensors)) {
		const first = earliest(sensors, (s) => s.rechecked_at);
		const place = placeOf(first.location_name, first.target);
		rows.push({
			id: `rechecked:${key}`,
			kind: 'sensor_rechecked',
			...tierOf(first.tier),
			occurredAt: first.rechecked_at,
			members: membersOf(sensors),
			active: true,
			locationKey: key,
			message:
				sensors.length === 1
					? `${first.name} in ${place} is being checked again from scratch: its last check was recorded by an earlier release and can’t be read.`
					: `${sensors.length} sensors in ${place} are being checked again from scratch, starting with ${first.name}: their last checks were recorded by an earlier release and can’t be read.`
		});
	}
	for (const [key, calendars] of byPlace(problems.dropped_calendar_times)) {
		const first = earliest(calendars, (c) => c.dropped_at);
		const place = placeOf(first.location_name, first.target);
		rows.push({
			id: `dropped:${key}`,
			kind: 'calendar_times_dropped',
			...tierOf(first.tier),
			occurredAt: first.dropped_at,
			members: membersOf(calendars),
			active: true,
			locationKey: key,
			message:
				calendars.length === 1
					? `${first.name} in ${place} won’t tick ${droppedTimes(first.times)}: its previous definition was published by an earlier release and can’t be read.`
					: `${calendars.length} calendars in ${place} dropped pending times, starting with ${first.name}, which won’t tick ${droppedTimes(first.times)}.`
		});
	}
	for (const [key, items] of skippedByPlace(problems.skipped_events)) {
		const first = earliest(items, (e) => e.skipped_at);
		const place = first.location_name && first.target ? placeOf(first.location_name, first.target) : null;
		const what = items.length === 1 ? `A stored ${first.event_type} event` : `${items.length} stored events, starting with a ${first.event_type} event,`;
		rows.push({
			id: `unread:${key || 'server'}`,
			kind: 'unreadable_event_skipped',
			...tierOf(first.tier),
			occurredAt: first.skipped_at,
			members: [...new Set(items.map((e) => String(e.storage_id)))].sort(),
			active: true,
			locationKey: key || null,
			message: `${what}${place ? ` in ${place}` : ''} can’t be read by this release, so webhooks and platform sensors skipped ${items.length === 1 ? 'it' : 'them'} and carried on: ${first.reason}.`
		});
	}
	return rows;
}

/** The problems of one location target, and those of the whole server, which reach every location. */
export const problemsAt = (problems: readonly Problem[], locationKey: string) => problems.filter((p) => p.locationKey === locationKey || p.locationKey === null);
