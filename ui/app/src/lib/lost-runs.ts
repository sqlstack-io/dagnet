// What the Lost runs page reads and changes on `dgn server`: runs whose task process stopped answering while they held nodes.
import type { components } from '@sqlstack/dagnet-ui/schema';
import { toLostRunBlock, type LostRunBlock } from '@sqlstack/dagnet-ui/queue';
import { post } from '$lib/run-page';
import { read } from '$lib/runs';

type Scope = { locationId: string; target: string };

export async function listLostRuns(scope: Scope): Promise<LostRunBlock[]> {
	const blocks = await read<components['schemas']['LostRunBlock'][]>(`/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}/lost-run-blocks`);
	return blocks.map(toLostRunBlock);
}

/** Tells the server the lost run's work has stopped, which frees the nodes it held. */
export function confirmStopped(runId: string, reason: string): Promise<unknown> {
	return post(`/runs/${encodeURIComponent(runId)}/confirm-stopped`, { reason, from: 'ui' });
}
