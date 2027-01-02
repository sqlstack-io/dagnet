// What the selection state reads of the app it runs in, set once as the app starts.

import type { selectorSuggestions, SelectorIcons } from '../selector-suggest';
import type { SelectionEvaluation, SelectionVocabulary } from './types';

export type SelectionScope = { locationId: string; target?: string; publicationId?: string | null };

export type SelectionHost = {
	/** The page's address now; read inside effects, so a reactive getter. */
	readonly url: URL;
	/** Goes to `url`, replacing the history entry with `replaceState`. */
	goto(url: URL, options: { replaceState?: boolean; noScroll: true; keepFocus: true }): Promise<void>;
	/** The location the selection is read at; null while there is none. */
	readonly scope: SelectionScope | null;
	/** Nothing is ever selected, as in a demo whose recording holds no selection's answer. */
	readonly readOnly: boolean;
	/** Where this browser keeps recent selections. */
	recentKey: string;
	/** Whether the server evaluates selections and lists their vocabulary. */
	supports(read: 'evaluateSelection' | 'selectionVocabulary'): boolean;
	evaluateSelection(scope: SelectionScope, request: { select: string; exclude: string; offset?: number; limit: number }): Promise<SelectionEvaluation>;
	selectionVocabulary(scope: SelectionScope): Promise<SelectionVocabulary>;
	/** The product's selector types, for the field's suggestions. */
	suggestions: ReturnType<typeof selectorSuggestions<string>>;
	/** Icons of the product's own selector types. */
	icons: SelectorIcons;
	/** The CLI the bar names and copies, such as `sqb` or `dgn`. */
	cli: string;
	/** Singular name of a selected item. */
	nodeNoun?: string;
	/** Command to show on Copy and the shell text for this selection. */
	copyCommand?: { label: string; format(selection: { select: string; exclude: string }): string };
	/** Whether the server launches runs from a selection, and the person may: Build these. */
	readonly canLaunch: boolean;
	/** Why Build these is off for this person, such as `Requires run.adhoc`; null when it is on. */
	launchRefusal(): string | null;
	/** Opens the plan of building the selection. */
	plan(selection: { select: string; exclude: string }): void;
	/** A link inside the app. */
	to(path: string): string;
};

let current: SelectionHost | null = null;

/** Reads selections through `host` from now on. */
export function useSelectionHost(host: SelectionHost) {
	current = host;
}

export function selectionHost(): SelectionHost {
	if (!current) throw new Error('The app sets its selection host before a page creates a selection.');
	return current;
}
