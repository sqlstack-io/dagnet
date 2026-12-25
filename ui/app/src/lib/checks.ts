// What the checks pages read of `dgn server`: each asset check's newest result, a check's history and what it checks.
import type { components } from '@sqlstack/dagnet-ui/schema';
import type { CheckEvaluation, CheckOutcome, CheckRow } from '@sqlstack/dagnet-ui/checks';
import { read } from '$lib/runs';

type Wire = components['schemas'];
type Scope = { locationId: string; target: string };

/** An asset check as the list shows it: the assets it reads besides the shared row. */
export type AssetCheck = CheckRow & { checks: string[]; /** The keys of the nodes it reads. */ reads: string[] };

/** One result in a check's history. */
export type CheckResult = { runId: string; outcome: CheckOutcome; endedAt: string | null };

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

/** Every check of the current snapshot with its newest result, by name; a check that never ran has none. */
export async function listChecks(scope: Scope): Promise<AssetCheck[]> {
	const [nodes, latest] = await Promise.all([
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
				latest: result ? evaluation(result) : null,
				recentOutcomes: null,
				checks: n.depends_on.map(bareName),
				reads: n.depends_on
			};
		})
		.sort((a, b) => a.name.localeCompare(b.name));
}

/** One check and its newest results, newest first; null when the current snapshot has no such check. */
export async function readCheck(scope: Scope, key: string): Promise<{ check: AssetCheck; results: CheckResult[] } | null> {
	const [checks, history] = await Promise.all([
		listChecks(scope),
		read<Wire['DecidedNode'][]>(`${base(scope)}/checks/${encodeURIComponent(key)}?limit=50`)
	]);
	const check = checks.find((c) => c.id === key);
	if (!check) return null;
	return { check, results: history.map((r) => ({ runId: r.run_id, outcome: outcomeOf(r.status), endedAt: r.ended_at ?? null })) };
}
