// What Overview reads of `dgn server` besides what other pages read: the newest runs, who acknowledged which run
// and which condition, and acknowledging them.
import type { AttentionAcknowledgement, AutomaticWithdrawal, ConditionShape } from '@sqlstack/dagnet-ui/attention-conditions';
import type { Run } from '@sqlstack/dagnet-ui/runs';
import type { RunListingWire } from '@sqlstack/dagnet-ui/run-wire';
import { toRun } from '@sqlstack/dagnet-ui/run-wire';
import type { components } from '@sqlstack/dagnet-ui/schema';
import type { RunAcknowledgement } from '$lib/attention';
import { post } from '$lib/run-page';
import { read } from '$lib/runs';

type Wire = components['schemas'];
type Scope = { locationId: string; target: string };

/** The newest runs Overview looks through. */
const RUNS = 200;

const base = (scope: Scope) => `/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}`;

/** The newest runs, newest first. */
export async function readRecentRuns(scope: Scope): Promise<Run[]> {
	const listing = await read<RunListingWire>(`${base(scope)}/runs?limit=${RUNS}`);
	return listing.runs.map((r) => toRun(r, scope.locationId, 0));
}

/** Who acknowledged each run, by run ID. */
export async function readRunAcknowledgements(scope: Scope): Promise<Map<string, RunAcknowledgement>> {
	const acks = await read<Wire['RunAcknowledgement'][]>(`${base(scope)}/acknowledgements`);
	return new Map(acks.map((a) => [a.run_id, { by: a.acknowledged_by, at: a.acknowledged_at }]));
}

/** The target's condition acknowledgements and the server's snooze, in seconds; null without a time limit. */
export async function readConditionAcknowledgements(scope: Scope): Promise<{ acknowledgements: AttentionAcknowledgement[]; snoozeSeconds: number | null }> {
	const wire = await read<Wire['AttentionAcknowledgements']>(`${base(scope)}/attention-acknowledgements`);
	return {
		acknowledgements: wire.acknowledgements.map((a) => ({ eventId: a.event_id, key: a.key, shape: a.shape as ConditionShape, by: a.acknowledged_by, at: a.acknowledged_at, until: a.until ?? null })),
		snoozeSeconds: wire.snooze_seconds ?? null
	};
}

export function acknowledgeRun(scope: Scope, runId: string, acknowledged: boolean): Promise<Wire['MutationResponse']> {
	return post(`${base(scope)}/acknowledgements`, { run_id: runId, acknowledged, event_id: crypto.randomUUID() } satisfies Wire['AcknowledgementRequest']);
}

/** Acknowledges a condition as it looks now, or withdraws that; `automatic` is a withdrawal the page makes once it cleared. */
export function acknowledgeCondition(scope: Scope, key: string, shape: ConditionShape, acknowledged: boolean, automatic?: AutomaticWithdrawal): Promise<Wire['MutationResponse']> {
	return post(`${base(scope)}/attention-acknowledgements`, {
		key,
		shape,
		acknowledged,
		event_id: automatic?.eventId ?? crypto.randomUUID(),
		reason: automatic?.reason ?? null,
		withdraws: automatic?.withdraws ?? null
	} satisfies Wire['AttentionAcknowledgementRequest']);
}
