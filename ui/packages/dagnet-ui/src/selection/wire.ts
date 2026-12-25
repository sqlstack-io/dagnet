// The server's selection answers in the selection bar's shapes.

import type { components } from '../schema';
import type { SelectionEvaluation, SelectionProblem } from './types';

type Wire = components['schemas'];

export function toSelectionEvaluation(wire: Wire['SelectionEvaluation']): SelectionEvaluation {
	return {
		snapshotId: wire.snapshot_id ?? null,
		count: wire.count,
		audits: wire.audits ?? 0,
		keys: wire.keys,
		nextOffset: wire.next_offset ?? null,
		error: toSelectionProblem(wire.error)
	};
}

/** Why the server refuses a selection; null when it doesn't. */
export function toSelectionProblem(problem: Wire['SelectionProblem'] | null | undefined): SelectionProblem | null {
	return problem
		? {
				code: problem.code ?? null,
				message: problem.message,
				help: problem.help ?? null,
				location: problem.location ?? null,
				suggestions: problem.suggestions,
				refused: problem.refused ? toRefusal(problem.refused) : null
			}
		: null;
}

/** The server's refused part: its index as `part`, and a bare name or glob as type `null`. */
function toRefusal(refused: Wire['SelectionRefusal']): NonNullable<SelectionProblem['refused']> {
	const bare = refused.type === 'name' || refused.type === 'glob';
	return { part: refused.index, type: bare ? null : refused.type, value: refused.value };
}
