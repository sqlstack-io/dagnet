// What the Snapshots page reads of `dgn server`: each publication, what it changed, and the runs that followed it.
import type { components } from '@sqlstack/dagnet-ui/schema';
import { nodeChangeGroups as sharedNodeChangeGroups, toSnapshotChanges, type NodeChange, type NodeChangeGroup, type SnapshotChange } from '@sqlstack/dagnet-ui/changes';
import type { RunListingWire } from '@sqlstack/dagnet-ui/run-wire';
import { read } from '$lib/runs';

type Scope = { locationId: string; target: string };

/** How many publications the page lists. */
const SNAPSHOTS = 50;
/** The newest runs read to find each publication's first runs. */
const RUNS = 200;

const NOUNS: Record<string, [string, string]> = { asset: ['asset', 'assets'], check: ['check', 'checks'] };

/** Publications newest first, with the runs that ran on each. */
export async function listSnapshots(scope: Scope): Promise<SnapshotChange[]> {
	const base = `/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}`;
	const [snapshots, runs] = await Promise.all([
		read<components['schemas']['PublishedSnapshot_AssetDocument'][]>(`${base}/snapshots?limit=${SNAPSHOTS}`),
		read<RunListingWire>(`${base}/runs?limit=${RUNS}`)
	]);
	const following = runs.runs.map((r) => ({
		id: r.run_id,
		jobKey: r.job_key ?? null,
		kind: r.kind,
		status: r.status,
		startedAt: r.started_at ?? null,
		queuedAt: r.queued_at,
		snapshotId: r.snapshot_id,
		parentRunId: r.parent_run_id ?? null
	}));
	return toSnapshotChanges(snapshots, following, {
		kindOf: (prefix) => (prefix in NOUNS ? prefix : null),
		environmentDetail: 'The project’s dependencies or the dgn version changed'
	});
}

/** A deploy's node changes counted by change and kind, largest first, such as 252 added assets. */
export const nodeChangeGroups = (nodes: readonly NodeChange[]): NodeChangeGroup[] =>
	sharedNodeChangeGroups(nodes, (kind, count) => (NOUNS[kind] ?? [kind, `${kind}s`])[count === 1 ? 0 : 1], 'node');
