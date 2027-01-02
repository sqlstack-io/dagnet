// What the catalog list reads of the app it runs in.

import type { Snippet } from 'svelte';
import type { Resource } from '@sqlstack/ui-kit/list/resource';
import type { CatalogNode } from './types';
import type { CatalogVocabulary } from './vocabulary';

export type CatalogListHost<N extends CatalogNode> = {
	/** The page's address: `q`, `kind`, `status` and `view`, and the selection. */
	readonly url: URL;
	/** Replaces the page's address, as the folder view's toggle does. */
	replaceUrl(url: URL): Promise<void>;
	to(path: string): string;
	openRow(event: MouseEvent, path: string): void;
	readonly now: number;
	readonly catalog: Resource<N[]>;
	vocabulary: CatalogVocabulary;
	/** Nothing can be selected, as in a demo. */
	readonly readOnly: boolean;
	/** The kind tabs over the list, such as Models and Seeds, or Assets and Checks. */
	kindTabs: { ids: readonly string[]; of(kind: string): string; label(id: string): string; parse(value: string | null): string | null };
	/** A node's own page; null when the server has none to open. */
	nodeHref(key: string): string | null;
	/** Heading for the host's timestamp column. */
	builtLabel?: string;
	/** Text when neither a build nor a status time is available. Defaults to Never. */
	emptyTimeLabel?: string;
	/** The Last built cell's tooltip, such as which run built it. */
	builtTitle?(node: N): string;
	/** The node's last build, when the product records it apart from the node's status, as SQLBuild does: the Last built cell shows its time, and `title` as its tooltip. */
	built?(node: N): { at: string; title: string } | null;
	/** A filter of the product's own beside Status, such as DagNet's Discovered: it draws its control and keeps the rows. */
	filter?: { keep(node: N): boolean; control: Snippet };
};
