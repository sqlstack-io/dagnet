// How the shared selection bar reads `dgn server`: the nodes a pair of `dgn build` selectors picks in the current
// snapshot, the tags, kinds and names they can name, and DagNet's selector types for its suggestions.
import { goto } from '$app/navigation';
import { page } from '$app/state';
import BoxIcon from '@lucide/svelte/icons/box';
import SendIcon from '@lucide/svelte/icons/send';
import ShieldCheckIcon from '@lucide/svelte/icons/shield-check';
import type { components } from '@sqlstack/dagnet-ui/schema';
import { useSelectionHost, type SelectionScope } from '@sqlstack/dagnet-ui/selection/host';
import type { SelectionVocabulary } from '@sqlstack/dagnet-ui/selection/types';
import { toSelectionEvaluation } from '@sqlstack/dagnet-ui/selection/wire';
import { selectorSuggestions } from '@sqlstack/dagnet-ui/selector-suggest';
import { to } from '$lib/app';
import { planHref } from '$lib/plan';
import { place } from '$lib/place.svelte';
import { read } from '$lib/runs';
import { selectionPath, vocabularyOf } from '$lib/snapshots';

type Wire = components['schemas'];

const targetScope = (scope: SelectionScope) => ({ locationId: scope.locationId, target: scope.target ?? '' });

/** DagNet's selector types, as `dgn build -s` reads them. */
export const SELECTORS = selectorSuggestions<string>([
	{ type: 'tag', hint: 'nodes with a tag', values: { list: 'tags', group: 'Tags' } },
	{ type: 'kind', hint: 'every node of one kind: asset, check, sink', values: { list: 'kinds', group: 'Kinds' } },
	{ type: 'job', hint: 'everything a job selects; globs allowed' },
	{ type: 'asset', hint: 'an asset, by name' },
	{ type: 'check', hint: 'a check, by name' },
	{ type: 'sink', hint: 'a sink, by name' }
]);

/** Lets the shared selection bar read selections from `dgn server`; called once as the app starts. */
export function startSelection() {
	useSelectionHost({
		get url() {
			return page.url;
		},
		goto: (url, options) => goto(url, options),
		get scope() {
			return place.scope && { ...place.scope, publicationId: place.snapshot?.snapshot_id ?? null };
		},
		readOnly: false,
		recentKey: 'dagnet.selection.recent',
		supports: () => true,
		async evaluateSelection(scope, request) {
			const query = new URLSearchParams({ limit: String(request.limit) });
			if (request.select) query.set('select', request.select);
			if (request.exclude) query.set('exclude', request.exclude);
			if (request.offset) query.set('offset', String(request.offset));
			return toSelectionEvaluation(await read<Wire['SelectionEvaluation']>(`${selectionPath(targetScope(scope))}?${query}`));
		},
		async selectionVocabulary(scope): Promise<SelectionVocabulary> {
			const v = await vocabularyOf(targetScope(scope));
			// The shared type indexes its lists by any name, which a literal with `snapshotId` beside them can't state.
			return { snapshotId: v.snapshot_id ?? null, tags: v.tags, kinds: v.kinds, names: v.names } as unknown as SelectionVocabulary;
		},
		suggestions: SELECTORS,
		icons: { asset: BoxIcon, check: ShieldCheckIcon, sink: SendIcon },
		cli: 'dgn',
		canLaunch: true,
		launchRefusal: () => (place.can('job.run') ? null : 'Requires job.run'),
		plan: (selection) => void goto(to(planHref(selection))),
		to
	});
}
