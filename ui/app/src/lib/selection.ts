// What the Selection page reads of `dgn server`: the nodes a pair of `dgn build` selectors picks in the current
// snapshot, and the tags, kinds and names they can name.
import type { components } from '@sqlstack/dagnet-ui/schema';
import { read } from '$lib/runs';

type Wire = components['schemas'];
type Scope = { locationId: string; target: string };

/** How many selected keys the page lists; the count covers the rest. */
export const SELECTION_PAGE = 500;

const base = (scope: Scope) => `/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}`;

export function evaluate(scope: Scope, select: string, exclude: string): Promise<Wire['SelectionEvaluation']> {
	const query = new URLSearchParams({ limit: String(SELECTION_PAGE) });
	if (select.trim()) query.set('select', select.trim());
	if (exclude.trim()) query.set('exclude', exclude.trim());
	return read(`${base(scope)}/selection?${query}`);
}

export type Vocabulary = { tags: Wire['VocabularyEntry'][]; kinds: Wire['VocabularyEntry'][] };

export async function readVocabulary(scope: Scope): Promise<Vocabulary> {
	const v = await read<Wire['AssetVocabulary']>(`${base(scope)}/selection/vocabulary`);
	return { tags: v.tags, kinds: v.kinds };
}
