// What the lineage page reads of the app it runs in.

import type { Resource } from '@sqlstack/ui-kit/list/resource';
import type { CatalogNode } from '../catalog/types';
import type { CatalogVocabulary } from '../catalog/vocabulary';

export type LineageHost = {
	/** The page's address as it opened: `?focus=` and the selection. */
	readonly url: URL;
	/**
	 * Every node of the current snapshot with its build state, and `listing`, the nodes without their states, which
	 * changes only when the nodes themselves are read again: a new listing may redraw the graph, a state change never does.
	 */
	readonly catalog: Resource<CatalogNode[]> & { readonly listing: readonly CatalogNode[] | undefined };
	vocabulary: CatalogVocabulary;
	/** Classify existing upstream links without changing selection or layout. */
	edgeKind?: (upstream: string, downstream: string) => 'feeds' | 'reads';
	/** Nothing can be selected, as in a demo: the folder tree only opens and closes. */
	readonly readOnly: boolean;
	/** A node's own page, for the details panel's link; null while it has none. */
	nodeHref(key: string): string | null;
};
