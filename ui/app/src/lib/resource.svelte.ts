import { untrack } from 'svelte';
import { channelMatches } from '@sqlstack/dagnet-ui/change-channels';
import type { Resource } from '@sqlstack/ui-kit/list/resource';
import { place } from '$lib/place.svelte';
import { watchChanges } from '$lib/runs';

type Scope = { locationId: string; target: string };

/** A read of the chosen location, loaded again when the server reports a change on one of `topics`, read as each change arrives; create it while a component starts. */
export function createResource<T>(load: (scope: Scope) => Promise<T>, topics: readonly string[] | (() => readonly string[])): Resource<T> {
	let data = $state<T | undefined>(undefined);
	let error = $state<string | null>(null);
	let loading = $state(false);
	let asked = 0;
	let current: Scope | null = null;
	const refresh = () => {
		const scope = current;
		if (!scope) return;
		const ask = ++asked;
		loading = true;
		load(scope).then(
			(value) => ask === asked && ((data = value), (error = null)),
			(e) => ask === asked && (error = e instanceof Error ? e.message : String(e))
		).finally(() => ask === asked && (loading = false));
	};
	$effect(() => {
		current = place.scope;
		// Only the scope reloads the read: what the loader reads as it starts is not followed.
		untrack(() => {
			data = undefined;
			refresh();
		});
		const scope = current;
		return scope ? watchChanges(scope, (channel) => channelMatches(channel, typeof topics === 'function' ? topics() : topics) && refresh()) : undefined;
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
