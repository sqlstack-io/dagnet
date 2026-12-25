// What a product's server answers about a selection, as the selection bar and its state read it.

import type { Vocabulary } from '../selector-suggest';

/** Where in the selection or except text a refused token sits. */
export type SelectionLocation = { field: 'select' | 'exclude'; token: string; start: number; end: number };

/** Why the server refuses a selection; `code` is null when the selection as a whole is refused. */
export type SelectionProblem = {
	code: string | null;
	message: string;
	/** The CLI's own help line, such as "did you mean 'orders'?". */
	help: string | null;
	location: SelectionLocation | null;
	/** Whole-token replacements, closest first. */
	suggestions: string[];
	/**
	 * The comma part of the located token the server refuses: its index among the token's parts, its selector
	 * type (`null` for a bare name or name pattern) and its value without type prefix or `+` markers.
	 * Null when the selection is refused as a whole or the part is a path between two nodes.
	 */
	refused: { part: number; type: string | null; value: string } | null;
};

/** What a selection and except select in the current publication: one page of keys and the total. */
export type SelectionEvaluation = {
	snapshotId: string | null;
	/** Every selected node and check. */
	count: number;
	/** How many of them are checks. */
	audits: number;
	keys: string[];
	nextOffset: number | null;
	error: SelectionProblem | null;
};

/** The values each selector type takes in the current publication, for autocomplete; each product names its own lists. */
export type SelectionVocabulary = Vocabulary<string>;
