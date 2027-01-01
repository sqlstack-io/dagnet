import { isRefusal } from '@sqlstack/dagnet-ui/api-errors';
import { isActiveRun } from '@sqlstack/dagnet-ui/run-status';
import { plural } from '@sqlstack/ui-kit/counts';
import { untrack } from 'svelte';
import { channelMatches } from '../change-channels';
import { hidden, onVisibilityChange } from '../document-activity';
import { withinRun, type RunRow, type RunTabCounts, type UnreadableRun } from '../runs';
import type { RunDelta, RunsCapability, RunsHost } from './host';
import { eligibleIds, readParams, toQuery, writeParams } from './index';
import { HOURS } from './params';
import type { BulkAction, DisplayRow, Freshness, ListParams } from './types';

const PAGE = 50;
/** Live signals refetch at most this often: the first immediately, then one trailing. */
const SIGNAL_GAP_MS = 300;
/** A shown run's progress, such as its node counts, refetches at most this often: a busy run moves many times a second. */
const PROGRESS_GAP_MS = 3000;
/** Safety refresh in case a signal was missed. */
const SAFETY_MS = 5 * 60_000;

/** The first page of each filter, for this page load only, so coming back to the list shows it at once while it reloads. */
const remembered = new Map<string, { rows: RunRow[]; nextCursor: string | null; counts: RunTabCounts | null }>();

function message(error: unknown): string {
	return error instanceof Error ? error.message : String(error);
}

/** Runs list state: URL-backed filters, cursor-paged rows, tab counts, selection and bulk actions. */
export function createRunsState(host: RunsHost) {
	const params = $derived(readParams(host.url.searchParams));
	/** Changes when the rows need reloading from the start (the view switch doesn't count). */
	const key = $derived(JSON.stringify({ ...params, view: undefined }));

	let rows = $state<RunRow[]>([]);
	/** Runs among those read for the rows shown that the server couldn't read. */
	let unreadable = $state<UnreadableRun[]>([]);
	let nextCursor = $state<string | null>(null);
	let loading = $state(true);
	/** Loading rows from the start of a filter, as opposed to refreshing the ones shown. */
	let resetting = $state(true);
	let loadingMore = $state(false);
	let error = $state<string | null>(null);
	let updatedAt = $state<number | null>(null);
	let counts = $state<RunTabCounts | null>(null);
	let countsError = $state(false);
	let expanded = $state<Set<string>>(new Set());
	let children = $state<Record<string, RunRow[]>>({});
	const childReads = new Map<string, symbol>();
	let request = 0;
	let countsRequest = 0;
	let pagesShown = 1;
	let windowSize = $state(PAGE);
	let previousFilter: string | undefined;
	let missed = false;
	let duringRead: RunDelta | undefined;

	function mergeRows(delta: RunDelta, recovering = false): boolean {
		if (hidden() || loadingMore || delta.unreadable.length || windowSize > 1000) return false;
		if ((!host.queryAware || !delta.members) && (expanded.size || pagesShown !== 1 || rows.length > PAGE ||
			params.tab !== 'all' || params.q || params.range !== 'any' || params.children)) return false;
		if (pagesShown > 1 && delta.nextCursor && delta.order.length < rows.length) return false;
		if (loading) {
			// A gap read can overlap the next event. Keep only the newest row per visible ID.
			const latest = new Map([...(duringRead?.rows ?? []), ...delta.rows].map((row) => [row.run.id, row]));
			const members = { ...duringRead?.members, ...delta.members };
			const visible = new Set([...delta.order, ...Object.values(members).flat()]);
			duringRead = { ...delta, members, rows: [...visible].flatMap((id) => latest.get(id) ?? []) };
			return true;
		}
		if (error || unreadable.length) return false;
		// Missing rows have no event ID to compare. Reconcile conflicting snapshots.
		if (recovering && (expanded.size || params.tab !== 'all' || toQuery(params, 0).filter?.statuses?.length) &&
			(delta.order.length !== rows.length || rows.some((row, i) => row.run.id !== delta.order[i]))) return false;
		if (recovering) for (const [parent, ids] of Object.entries(delta.members ?? {})) {
			const group = new Set(children[parent]?.map(row => row.run.id));
			if (group.size !== ids.length || ids.some(id => !group.has(id))) return false;
		}
		const byId = new Map(rows.map((row) => [row.run.id, row]));
		for (const parent of expanded) for (const child of children[parent] ?? []) byId.set(child.run.id, child);
		// A child update also carries its parent. If the snapshots already cover both,
		// keep their newer child without treating the unchanged parent as a mixed batch.
		if (recovering && delta.rows.length === 2 && counts?.active === delta.counts.active &&
			counts.queued === delta.counts.queued && counts.queue === delta.counts.queue && nextCursor === delta.nextCursor) {
			const parent = delta.rows.find(row => expanded.has(row.run.id));
			const child = delta.rows.find(row => row !== parent);
			if (parent?.eventId && child?.eventId && delta.members?.[parent.run.id]?.includes(child.run.id) &&
				byId.get(parent.run.id)?.eventId === parent.eventId && byId.get(parent.run.id)?.run.status === parent.run.status &&
				(byId.get(child.run.id)?.eventId ?? 0) > child.eventId) return true;
		}
		// SSE sequence orders messages, not the REST snapshot. Never roll its rows or counts back.
		for (const row of delta.rows) {
			const held = byId.get(row.run.id);
			// One stale row can be ignored. A batch can also contain newer rows, so reconcile its totals with REST.
			if (held && ((held.eventId ?? 0) > (row.eventId ?? 0) ||
				(!isActiveRun(held.run.status) && isActiveRun(row.run.status)))) return delta.rows.length === 1;
			byId.set(row.run.id, row);
		}
		if (!delta.order.every((id) => byId.has(id))) return false;
		for (const [parent, ids] of Object.entries(delta.members ?? {})) {
			if (!expanded.has(parent) || !ids.every((id) => byId.has(id))) return false;
			childReads.delete(parent);
			children[parent] = ids.map((id) => byId.get(id)!).reverse();
		}
		rows = delta.order.map((id) => byId.get(id)!);
		counts = delta.counts;
		nextCursor = delta.nextCursor;
		updatedAt = Date.now();
		return true;
	}

	const memoryKey = (locationId: string) => `${host.userName ?? ''}|${locationId}|${key}`;

	function update(patch: Partial<ListParams>) {
		host.replaceUrl(writeParams(host.url, { ...params, ...patch }));
	}

	async function loadRows(mode: 'reset' | 'refresh' | 'more') {
		const scope = host.scope;
		if (!scope) return;
		if (hidden()) {
			if (mode === 'reset') {
				// The previous filter's page and counts must not populate this filter.
				request++;
				countsRequest++;
				resetting = true;
				loadingMore = false;
			}
			missed = true;
			return;
		}
		const query = toQuery(params, Date.now());
		if (mode === 'more') {
			if (!nextCursor || loadingMore) return;
			loadingMore = true;
		} else {
			countsRequest++;
			loading = true;
			if (mode === 'reset') resetting = true;
		}
		const id = ++request;
		duringRead = undefined;
		try {
			const wanted = mode === 'refresh' ? Math.max(PAGE, rows.length) : PAGE;
			const page = host.client.listRunRows(scope, {
				...query,
				cursor: mode === 'more' ? nextCursor : null,
				limit: wanted
			});
			// A child delta may name siblings only available in the group snapshot.
			const result = mode !== 'more' && expanded.size
				? (await Promise.all([page, ...[...expanded].map(loadChildren)] as const))[0]
				: await page;
			if (id !== request) return;
			// A sparse filter or a long list can span several server windows. Never
			// follow more cursors on a refresh than the reader already loaded.
			let pages = 1;
			while (mode === 'refresh' && result.counts && result.nextCursor && result.rows.length < wanted && pages < pagesShown) {
				if (hidden()) {
					missed = true;
					return;
				}
				const next = await host.client.listRunRows(scope, { ...query, cursor: result.nextCursor, limit: wanted - result.rows.length });
				if (id !== request) return;
				result.rows = [...result.rows, ...next.rows];
				result.unreadable = [...result.unreadable, ...next.unreadable];
				result.nextCursor = next.nextCursor;
				pages++;
			}
			pagesShown = mode === 'more' ? pagesShown + 1 : pages;
			if (mode === 'more') windowSize += PAGE;
			rows = mode === 'more' ? [...rows, ...result.rows] : result.rows;
			unreadable = mode === 'more' && result.counts ? [...unreadable, ...result.unreadable] : result.unreadable;
			nextCursor = result.nextCursor;
			if (result.counts) {
				counts = result.counts;
				countsError = false;
			} else if (mode !== 'more') void loadCounts(countsRequest);
			error = null;
			updatedAt = Date.now();
			if (mode === 'reset') remembered.set(memoryKey(scope.locationId), { rows: result.rows, nextCursor, counts });
		} catch (e) {
			if (id !== request) return;
			error = message(e);
			// A refusal also drops the earlier rows, so a person whose access went sees the refusal, not old data.
			if (isRefusal(e)) {
				countsRequest++;
				remembered.delete(memoryKey(scope.locationId));
				rows = [];
				unreadable = [];
				nextCursor = null;
				counts = null;
			}
		} finally {
			if (id === request) {
				loading = false;
				resetting = false;
				loadingMore = false;
				if (duringRead && !error && !mergeRows(duringRead, true)) refresh();
				duringRead = undefined;
			}
		}
	}

	async function loadCounts(id: number) {
		const scope = host.scope;
		if (!scope || !host.client.runTabCounts) return;
		if (hidden()) {
			missed = true;
			return;
		}
		try {
			const result = await host.client.runTabCounts(scope, toQuery(params, Date.now(), 'all'));
			if (id !== countsRequest) return;
			counts = result;
			countsError = false;
			const kept = remembered.get(memoryKey(scope.locationId));
			if (kept) kept.counts = counts;
		} catch {
			if (id === countsRequest) countsError = true;
		}
	}

	async function loadChildren(parentId: string) {
		const scope = host.scope;
		if (!scope) return;
		const token = Symbol();
		childReads.set(parentId, token);
		try {
			const result = await host.client.listRunRows(scope, { parentRunId: parentId, includeChildren: true, limit: 200 });
			if (childReads.get(parentId) !== token || !expanded.has(parentId)) return;
			children = { ...children, [parentId]: [...result.rows].sort((a, b) => a.run.queuedAt.localeCompare(b.run.queuedAt) || a.run.id.localeCompare(b.run.id)) };
		} catch {
			if (childReads.get(parentId) === token) children = { ...children, [parentId]: [] };
		} finally {
			if (childReads.get(parentId) === token) childReads.delete(parentId);
		}
	}

	function refresh() {
		if (hidden()) {
			missed = true;
			return;
		}
		missed = false;
		void loadRows(resetting ? 'reset' : 'refresh');
	}

	// Reload from the start whenever the scope or the filters change.
	$effect(() => {
		void key;
		if (!host.scope) return;
		untrack(() => {
			const kept = remembered.get(memoryKey(host.scope!.locationId));
			rows = kept?.rows ?? [];
			nextCursor = kept?.nextCursor ?? null;
			counts = kept?.counts ?? null;
			countsError = false;
			selected = new Set();
			armed = null;
			windowSize = PAGE;
			expanded = new Set();
			childReads.clear();
			children = {};
			const filter = JSON.stringify(toQuery(params, 0));
			const changed = previousFilter !== undefined && previousFilter !== filter;
			previousFilter = filter;
			if (host.queryAware && changed && !hidden()) {
				// The new stream's initial all reads this filter after subscribing.
				request++;
				countsRequest++;
				loadingMore = false;
				loading = resetting = true;
			} else void loadRows('reset');
		});
	});

	// Live signals, rate-capped, paused while the tab is hidden; plus a slow safety refresh.
	$effect(() => {
		let last = 0;
		let trailing: { timer: ReturnType<typeof setTimeout>; due: number } | null = null;
		const fire = () => {
			if (trailing) clearTimeout(trailing.timer);
			trailing = null;
			last = Date.now();
			refresh();
		};
		const onSignal = (gap: number) => {
			if (hidden()) {
				missed = true;
				return;
			}
			const due = last + gap;
			if (due <= Date.now()) fire();
			else if (!trailing || due < trailing.due) {
				if (trailing) clearTimeout(trailing.timer);
				trailing = { timer: setTimeout(fire, due - Date.now()), due };
			}
		};
		// Runs change state under `runs`; a shown run under way also moves on under its own topic.
		const shownActive = (id: string) => [...rows, ...[...expanded].flatMap((parent) => children[parent] ?? [])].some((r) => r.run.id === id && isActiveRun(r.run.status));
		const hours = params.range === 'custom' || params.range === 'any' ? undefined : HOURS[params.range];
		const view = host.queryAware ? {
			query: { ...toQuery(hours ? { ...params, range: 'any' } : params, 0), limit: Math.min(1000, windowSize) },
			expanded: [...expanded], hours
		} : undefined;
		const off = host.onChange((channel, delta) => {
			if (delta) {
				if (!mergeRows(delta)) onSignal(SIGNAL_GAP_MS);
			} else if (channelMatches(channel, ['runs'])) onSignal(SIGNAL_GAP_MS);
			else if (channel.startsWith('run:') && shownActive(channel.slice(4))) onSignal(PROGRESS_GAP_MS);
		}, view);
		const stop = onVisibilityChange((paused) => {
			// A reopened feed sends `all` once it is listening, covering the hidden interval.
			if (!paused && missed && host.connection !== 'connecting') fire();
		});
		const safety = setInterval(fire, SAFETY_MS);
		return () => {
			off();
			stop();
			clearInterval(safety);
			if (trailing) clearTimeout(trailing.timer);
		};
	});

	function toggleExpanded(id: string) {
		const next = new Set(expanded);
		if (next.has(id)) next.delete(id);
		else {
			next.add(id);
			if (!host.queryAware) void loadChildren(id);
		}
		expanded = next;
	}

	const display = $derived.by((): DisplayRow[] => {
		const out: DisplayRow[] = [];
		for (const row of rows) {
			out.push({ key: row.run.id, row, child: false });
			if (expanded.has(row.run.id)) for (const c of children[row.run.id] ?? []) out.push({ key: `${row.run.id}/${c.run.id}`, row: c, child: true });
		}
		return out;
	});

	// ---- live indicator ----
	const freshness = $derived.by((): Freshness => {
		if (host.connection === 'offline') return 'stale';
		if (updatedAt != null && host.now - updatedAt > SAFETY_MS + 30_000) return 'stale';
		if (host.connection === 'live') return 'live';
		return host.connection === 'connecting' ? 'connecting' : 'reconnecting';
	});

	// ---- selection and bulk actions ----
	let selected = $state<Set<string>>(new Set());
	let armed = $state<BulkAction | 'cancel_all' | null>(null);
	let busy = $state<BulkAction | 'cancel_all' | null>(null);
	let result = $state<{ text: string; failed: boolean } | null>(null);

	const known = $derived(new Map([...rows, ...Object.values(children).flat()].map((r) => [r.run.id, r])));
	const selectedRows = $derived([...selected].map((id) => known.get(id)).filter((r): r is RunRow => !!r));
	const can = (c: RunsCapability) => host.can(c);
	const eligibleFor = $derived({
		cancel: eligibleIds('cancel', selectedRows, can),
		rerun: eligibleIds('rerun', selectedRows, can),
		from_failure: eligibleIds('from_failure', selectedRows, can)
	});

	function setSelected(next: Set<string>) {
		selected = next;
		armed = null;
	}

	function toggleSelected(id: string) {
		const next = new Set(selected);
		if (next.has(id)) next.delete(id);
		else next.add(id);
		setSelected(next);
	}

	const allVisibleSelected = $derived(display.length > 0 && display.every((d) => selected.has(d.row.run.id)));
	function toggleAll() {
		setSelected(allVisibleSelected ? new Set() : new Set(display.map((d) => d.row.run.id)));
	}

	/** First click arms, second click runs; any selection change disarms. */
	async function bulk(action: BulkAction) {
		// Reruns are reviewed first, like every other run; only cancelling is confirmed here.
		if (action !== 'cancel') {
			// Several runs rerun as one selection: each whole run, or what didn't succeed in each.
			const select = eligibleFor[action].map((id) => (action === 'rerun' ? `run:${id}` : withinRun(id))).join(' ');
			host.open(host.selectionHref({ select, exclude: '' }));
			return;
		}
		if (armed !== action) {
			armed = action;
			return;
		}
		const scope = host.scope;
		const ids = eligibleFor[action];
		if (!scope || !ids.length) return;
		armed = null;
		busy = action;
		result = null;
		const outcomes = await Promise.allSettled(
			ids.map((id) => host.client.cancelRun(scope, id))
		);
		const failed = ids.filter((_, i) => outcomes[i].status === 'rejected');
		const firstError = outcomes.find((o): o is PromiseRejectedResult => o.status === 'rejected');
		const verb = 'Cancel requested for';
		const ok = ids.length - failed.length;
		result = failed.length
			? { text: `${ok ? `${verb} ${plural(ok, 'run')}. ` : ''}${failed.length} failed: ${message(firstError?.reason)}. The failed runs stay selected.`, failed: true }
			: { text: `${verb} ${plural(ok, 'run')}.`, failed: false };
		selected = new Set(failed);
		busy = null;
		refresh();
	}

	async function cancelAll() {
		if (armed !== 'cancel_all') {
			armed = 'cancel_all';
			return;
		}
		const scope = host.scope;
		if (!scope) return;
		armed = null;
		busy = 'cancel_all';
		result = null;
		try {
			const res = await host.client.cancelMatchingRuns(scope, toQuery(params, Date.now()));
			result = res.failed.length
				? { text: `Cancel requested for ${res.done.length} runs; ${res.failed.length} failed: ${res.failed[0].error}`, failed: true }
				: { text: `Cancel requested for ${plural(res.done.length, 'run')}.`, failed: false };
			selected = new Set(res.failed.map((f) => f.runId));
		} catch (e) {
			result = { text: message(e), failed: true };
		} finally {
			busy = null;
			refresh();
		}
	}

	return {
		host,
		get params() {
			return params;
		},
		update,
		get unreadable() {
			return unreadable;
		},
		get rows() {
			return rows;
		},
		get display() {
			return display;
		},
		get loading() {
			return loading;
		},
		get resetting() {
			return resetting;
		},
		get loadingMore() {
			return loadingMore;
		},
		get hasMore() {
			return nextCursor !== null;
		},
		get error() {
			return error;
		},
		get updatedAt() {
			return updatedAt;
		},
		get counts() {
			return counts;
		},
		get countsError() {
			return countsError;
		},
		get freshness() {
			return freshness;
		},
		get expanded() {
			return expanded;
		},
		get selected() {
			return selected;
		},
		get selectedRows() {
			return selectedRows;
		},
		get eligibleFor() {
			return eligibleFor;
		},
		get allVisibleSelected() {
			return allVisibleSelected;
		},
		get armed() {
			return armed;
		},
		get busy() {
			return busy;
		},
		get result() {
			return result;
		},
		dismissResult() {
			result = null;
		},
		clearSelection() {
			setSelected(new Set());
		},
		loadMore: () => loadRows('more'),
		refresh,
		toggleExpanded,
		toggleSelected,
		toggleAll,
		bulk,
		cancelAll
	};
}

export type RunsState = ReturnType<typeof createRunsState>;
