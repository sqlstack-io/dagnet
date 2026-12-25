// What the Snapshots page reads of `dgn server`: each publication, what it changed, and the runs that followed it.
import type { components } from '@sqlstack/dagnet-ui/schema';
import { toSnapshotChanges, type ChangeOp, type NodeChange, type NodeChangeGroup, type SnapshotChange } from '@sqlstack/dagnet-ui/changes';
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
export function nodeChangeGroups(nodes: readonly NodeChange[]): NodeChangeGroup[] {
	const groups = new Map<string, { op: ChangeOp; prefix: string; count: number }>();
	for (const n of nodes) {
		const prefix = n.key.includes(':') ? n.key.slice(0, n.key.indexOf(':')) : 'node';
		const id = `${n.op}\u0000${prefix}`;
		const group = groups.get(id) ?? { op: n.op, prefix, count: 0 };
		group.count += 1;
		groups.set(id, group);
	}
	return [...groups.values()]
		.sort((a, b) => b.count - a.count || a.prefix.localeCompare(b.prefix))
		.map(({ op, prefix, count }) => ({ op, prefix, count, noun: (NOUNS[prefix] ?? [prefix, `${prefix}s`])[count === 1 ? 0 : 1] }));
}
