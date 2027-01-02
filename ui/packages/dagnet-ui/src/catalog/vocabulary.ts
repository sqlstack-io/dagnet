// A product's words for its nodes, which the shared catalog and lineage views take from their host: SQLBuild names
// models, seeds and sources and selects folders by `path:`; DagNet names assets and checks.

import type { Component } from 'svelte';

export type NodeIcon = Component<{ size?: number; strokeWidth?: number; class?: string }>;

export type StatusChoice = { value: string; label: string; tone: string };

export type CatalogVocabulary = {
	/** A host with its own status vocabulary supplies the same keys for filtering and display. */
	statuses?: { choices: readonly StatusChoice[]; of(nodeKey: string): string | null };
	/** Icons by `CatalogNode.icon`; a missing key falls back to `default`. */
	icons: Readonly<Record<string, NodeIcon>> & { default: NodeIcon };
	/** Node kinds in the order summaries list them. */
	kindOrder: readonly string[];
	/** A kind's plural, as a summary counts it: `Models`, `Assets`. */
	kindPlural(kind: string): string;
	/** Whether a `path:` selector can name exactly a project directory; false where the product has none. */
	pathSelects(dir: string): boolean;
	/** The project directory a folder stands for, as `CatalogNode.folder` was worked out from it. */
	dirOfFolder(folder: string): string;
	/** A node key as a selector term. */
	selectorOf(key: string): string;
};

/** The icon `vocabulary` draws for a node. */
export const iconOf = (vocabulary: CatalogVocabulary, icon: string): NodeIcon => vocabulary.icons[icon] ?? vocabulary.icons.default;
