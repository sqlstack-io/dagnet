// What the checks pages read of `dgn server`: each asset check's newest result, a check's history and what it checks.
import type { components } from '@sqlstack/dagnet-ui/schema';
import type { CheckEvaluation, CheckOutcome, CheckRow } from '@sqlstack/dagnet-ui/checks';
import { read, type Change } from '$lib/runs';
import { place } from '$lib/place.svelte';
import { namedNode, namedProject } from '$lib/snapshots';

type Wire = components['schemas'];
type Scope = { locationId: string; target: string };

/** An asset check as the list shows it: the assets it reads besides the shared row. */
export type AssetCheck = CheckRow & {
	checks: string[];
	/** The keys of the nodes it reads. */
	reads: string[];
	/** `error` or `warn`, as the check declares it. */
	severity: string;
};


const base = (scope: Scope) => `/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}`;

/** `asset:orders` as `orders`. */
export const bareName = (key: string) => key.slice(key.indexOf(':') + 1);

const outcomeOf = (status: string): CheckOutcome => (status === 'success' ? 'pass' : 'fail');

function evaluation(wire: Wire['DecidedNode']): CheckEvaluation {
	return {
		id: wire.run_id,
		fingerprintRunId: wire.run_id,
		evaluatedAt: wire.ended_at ?? '',
		outcome: outcomeOf(wire.status),
		violationCount: null,
		measuredValue: null,
		evidenceCount: null,
		evidenceTruncated: false,
		ignored: false
	};
}

function outcomes(result?: Wire['DecidedNode']) {
	return {
		latest: result ? evaluation(result) : null,
		recentOutcomes: result?.recent_outcomes?.length ? result.recent_outcomes.map(outcomeOf) : null
	};
}

/** Default-target state updates never describe named snapshots. */
export function mergeChecks(held: AssetCheck[], change: Change): AssetCheck[] | undefined {
	if (change.full || !change.checks || place.snapshot) return undefined;
	if (!change.checks.length) return held;
	const results = new Map(change.checks.map((row) => [row.node_key, row]));
	return held.map((check) => {
		const result = results.get(check.id);
		return result ? { ...check, ...outcomes(result) } : check;
	});
}

/** Every check of the current snapshot with its newest result, by name; a check that never ran has none. */
export async function listChecks(scope: Scope): Promise<AssetCheck[]> {
	const project = place.snapshot ? await namedProject(scope, place.snapshot.name) : null;
	const [nodes, latest] = project ? [project.nodes, Object.entries(project.states).map(([node_key, state]): Wire['DecidedNode'] => ({ node_key, ...state }))] as const : await Promise.all([
		read<Wire['AssetNode'][]>(`${base(scope)}/nodes`),
		read<Wire['DecidedNode'][]>(`${base(scope)}/checks`)
	]);
	const results = new Map(latest.map((r) => [r.node_key, r]));
	return nodes
		.filter((n) => n.check)
		.map((n) => {
			const result = results.get(n.key);
			return {
				id: n.key,
				name: bareName(n.key),
				definition: null,
				evaluationMode: 'violations' as const,
				...outcomes(result),
				severity: n.severity ?? 'error',
				checks: n.depends_on.map(bareName),
				reads: n.depends_on
			};
		})
		.sort((a, b) => a.name.localeCompare(b.name));
}

/** One check and its newest results, newest first; null when the current snapshot has no such check. */
export async function readCheck(scope: Scope, key: string): Promise<{ check: AssetCheck; results: CheckEvaluation[] } | null> {
	const [checks, history] = await Promise.all([
		listChecks(scope),
		place.snapshot ? namedNode(scope, place.snapshot.name, key).then(({ runs }) => runs
			.filter((r) => r.status === 'success' || r.status === 'failed')
			.map((r) => ({ ...r, node_key: key }))) : read<Wire['DecidedNode'][]>(`${base(scope)}/checks/${encodeURIComponent(key)}?limit=50`)
	]);
	const check = checks.find((c) => c.id === key);
	if (!check) return null;
	return { check, results: history.map(evaluation) };
}
