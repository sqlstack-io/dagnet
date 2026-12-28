// What the Snapshots page reads of `dgn server`: each publication, what it changed, and the runs that followed it.
import type { components } from '@sqlstack/dagnet-ui/schema';
import { nodeChangeGroups as sharedNodeChangeGroups, toSnapshotChanges, type NodeChange, type NodeChangeGroup, type SnapshotChange } from '@sqlstack/dagnet-ui/changes';
import type { RunListingWire } from '@sqlstack/dagnet-ui/run-wire';
import { read } from '$lib/runs';
import { place } from '$lib/place.svelte';
import { person } from '$lib/person.svelte';

type Scope = { locationId: string; target: string };

export const snapshotPath = (scope: Scope) => `/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}/snapshot-names`;
export const listNames = (scope: Scope) => read<components['schemas']['SnapshotNames']>(snapshotPath(scope));

export const selectionPath = (scope: Scope) => place.snapshot
	? `${snapshotPath(scope)}/${encodeURIComponent(place.snapshot.name)}/selection`
	: `/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}/selection`;

export async function vocabularyOf(scope: Scope) {
	return place.snapshot ? (await namedProject(scope, place.snapshot.name)).vocabulary : read<components['schemas']['AssetVocabulary']>(`${selectionPath(scope)}/vocabulary`);
}

/** Share simultaneous reads for one signed-in person, never a previous refresh. */
function together<T>() {
	const pending = new Map<string, Promise<T>>();
	return (path: string) => {
		const key = JSON.stringify([person.bootstrap?.access.principal_id, place.snapshot?.snapshot_id, path]);
		const request = pending.get(key) ?? read<T>(path).finally(() => pending.delete(key));
		pending.set(key, request);
		return request;
	};
}

const project = together<components['schemas']['NamedProject']>();
const node = together<components['schemas']['NamedNode']>();
const namedPath = (scope: Scope, name: string) => `${snapshotPath(scope)}/${encodeURIComponent(name)}`;
export const namedProject = (scope: Scope, name: string) => project(namedPath(scope, name));
export const namedNode = (scope: Scope, name: string, key: string) => node(`${namedPath(scope, name)}/nodes/${encodeURIComponent(key)}`);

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
