import { channelMatches } from '@sqlstack/dagnet-ui/change-channels';
import { hidden, onVisibilityChange } from '@sqlstack/dagnet-ui/document-activity';
import type { Resource } from '@sqlstack/ui-kit/list/resource';
import { live } from '$lib/live.svelte';
import { place } from '$lib/place.svelte';
import { watchChanges, type Change } from '$lib/runs';

type Scope = { locationId: string; target: string };

/** What a server-wide read is given while the person may view no location. */
const NO_SCOPE: Scope = { locationId: '', target: '' };

/**
 * A read of the chosen location, loaded again when the server reports a change on one of `topics`, read as each change
 * arrives, and afresh when the scope or anything `load` reads as it starts changes, such as a page's route parameter.
 * Create it while a component starts.
 */
export function createResource<T>(
	load: (scope: Scope) => Promise<T>,
	topics: readonly string[] | (() => readonly string[]),
	/** `serverWide` loads even when the person may view no location, as for a read that ignores its scope; `everyMs` also reads
	 *  again on a timer, for facts that change without a change signal, such as a location going quiet; `scope` reads a
	 *  location other than the chosen one, as a location's own page does. */
	{ serverWide = false, everyMs, scope: scopeOf = () => place.scope, merge }: {
		serverWide?: boolean; everyMs?: number; scope?: () => Scope | null;
		/** Return undefined when the held data needs a fresh read. */
		merge?: (held: T, change: Change) => T | undefined;
	} = {}
): Resource<T> {
	let data = $state<T | undefined>(undefined);
	let error = $state<string | null>(null);
	let loading = $state(false);
	let asked = 0;
	let current: Scope | null = null;
	let missed = false;
	let resumed = $state(0);
	const refresh = () => {
		const scope = current ?? (serverWide ? NO_SCOPE : null);
		if (!scope) return;
		if (hidden()) {
			missed = true;
			return;
		}
		missed = false;
		const ask = ++asked;
		loading = true;
		load(scope).then(
			(value) => ask === asked && ((data = value), (error = null)),
			(e) => ask === asked && (error = e instanceof Error ? e.message : String(e))
		).finally(() => ask === asked && (loading = false));
	};
	$effect(() => {
		// Re-enter the effect so a load deferred at mount still tracks its route and filters.
		void resumed;
		const before = current;
		current = scopeOf();
		if (before?.locationId !== current?.locationId || before?.target !== current?.target) {
			asked++;
			data = undefined;
			error = null;
			loading = false;
		}
		refresh();
		const scope = current;
		return scope ? watchChanges(scope, (channel, change) => {
			if (!channelMatches(channel, typeof topics === 'function' ? topics() : topics)) return;
			if (merge && change && data !== undefined && !missed && !hidden() && !loading && !error) {
				const next = merge(data, change);
				if (next !== undefined) {
					data = next;
					return;
				}
			}
			if (missed && !hidden()) resumed++;
			else refresh();
		}) : undefined;
	});
	$effect(() => {
		const stop = onVisibilityChange((paused) => {
			if (paused || !missed) return;
			// Wait for the reopened stream's initial `all` rather than reading twice.
			if (!current || live.of(`${current.locationId}/${current.target}`) !== 'connecting') resumed++;
		});
		const timer = everyMs ? setInterval(refresh, everyMs) : undefined;
		return () => {
			stop();
			clearInterval(timer);
		};
	});
	return {
		get data() {
			return data;
		},
		get error() {
			return error;
		},
		get loading() {
			return loading;
		},
		refresh
	};
}
