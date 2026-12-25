// What the graph's cards read of the page they sit on, set once by the view that draws the graph.

import { getContext, setContext } from 'svelte';
import type { CatalogVocabulary } from '../catalog/vocabulary';

export type GraphHost = {
	/** The page clock, for "built 2h ago". */
	readonly now: number;
	/** A link inside the app. */
	to(path: string): string;
	/** The product's node icons, by `CatalogNode.icon`, as the cards draw them. */
	icons: CatalogVocabulary['icons'];
};

const KEY = Symbol('graph-host');

export const setGraphHost = (host: GraphHost) => setContext(KEY, host);

/** The host the surrounding view set. */
export function graphHost(): GraphHost {
	const host = getContext<GraphHost | undefined>(KEY);
	if (!host) throw new Error('A graph card was drawn outside a view that sets its graph host.');
	return host;
}
