import { plural } from '@sqlstack/ui-kit/counts';
import { formatAgo } from '@sqlstack/ui-kit/time';
import type { RunStatus } from './run-status';

export type ChangeOp = 'added' | 'removed' | 'changed' | 'renamed';
export type NodeChangeGroup = { op: ChangeOp; prefix: string; count: number; noun: string };

export type NodeChange<Kind extends string = string> = {
	key: string;
	kind: Kind | null;
	op: ChangeOp;
	/** Renames: the previous key. */
	formerKey: string | null;
	/** Only the compiled output changed, e.g. through a macro or variable. */
	compiledOnly: boolean;
	detail: string;
	columns: { name: string; op: ChangeOp; detail: string }[];
};

export type RoleChange = {
	role: string;
	op: ChangeOp;
};

/** The environment fingerprint (lock file, Python and host versions) changed. */
export type EnvironmentChange = { before: string; after: string; detail: string };

/** When a snapshot was published. */
export type Publication = Pick<SnapshotChange, 'generation' | 'publishedAt'>;

export type SnapshotChange<Kind extends string = string, RunKind extends string = string> = {
	snapshotId: string;
	generation: number;
	previousGeneration: number | null;
	/** Null when the project was published from outside a git checkout. */
	gitRevision: string | null;
	gitDirty: boolean;
	gitAuthor: string | null;
	publishedAt: string;
	nodes: NodeChange<Kind>[];
	roles: RoleChange[];
	environment: EnvironmentChange | null;
	/** The first runs after the deploy, oldest first. */
	followingRuns: { id: string; jobKey: string | null; kind: RunKind; status: RunStatus; startedAt: string | null; queuedAt: string }[];
};

export const changeOpLabel: Record<ChangeOp, string> = {
	added: 'Added',
	removed: 'Removed',
	changed: 'Changed',
	renamed: 'Renamed'
};

export const changeOpTone: Record<ChangeOp, string> = {
	added: 'var(--sb-success)',
	removed: 'var(--sb-error)',
	changed: 'var(--sb-stale)',
	renamed: 'var(--primary)'
};

/** e.g. "3 nodes · 1 role · environment". */
export function summarizeChange(change: SnapshotChange): string {
	const parts: string[] = [];
	if (change.nodes.length) parts.push(plural(change.nodes.length, 'node'));
	if (change.roles.length) parts.push(plural(change.roles.length, 'role'));
	if (change.environment) parts.push('environment');
	return parts.length ? parts.join(' · ') : 'No definition changes';
}

/**
 * A deploy's node changes counted by change and kind, largest first, such as 252 added models. `noun` names `count`
 * nodes of a kind, and `bare` is the kind of a key without a `kind:` prefix.
 */
export function nodeChangeGroups(nodes: readonly NodeChange[], noun: (kind: string, count: number) => string, bare: string): NodeChangeGroup[] {
	const groups = new Map<string, { op: ChangeOp; prefix: string; count: number }>();
	for (const n of nodes) {
		const prefix = n.key.includes(':') ? n.key.slice(0, n.key.indexOf(':')) : bare;
		const id = `${n.op}\u0000${prefix}`;
		const group = groups.get(id) ?? { op: n.op, prefix, count: 0 };
		group.count += 1;
		groups.set(id, group);
	}
	return [...groups.values()]
		.sort((a, b) => b.count - a.count || a.prefix.localeCompare(b.prefix))
		.map(({ op, prefix, count }) => ({ op, prefix, count, noun: noun(prefix, count) }));
}

/** A deploy lists its node changes one by one up to this many; more are counted by kind. */
export const NODE_LIST_LIMIT = 20;

/** Deploys that changed something the Recent changes panel shows. */
export const RECENT_DEPLOYS = 4;
/** Whether a deploy changed any definition: a node, a role or the environment. */
export function changedSomething(change: SnapshotChange): boolean {
	return change.nodes.length > 0 || change.roles.length > 0 || change.environment !== null;
}

/**
 * The newest deploys, newest first, up to and including the `limit`th one that changed something, so
 * deploys without changes between them are kept to be merged and never crowd out a real change.
 */
export function recentDeploys<T extends SnapshotChange>(changes: readonly T[], limit = RECENT_DEPLOYS): T[] {
	const taken: T[] = [];
	let changed = 0;
	for (const change of changes) {
		if (changed >= limit) break;
		taken.push(change);
		if (changedSomething(change)) changed += 1;
	}
	return taken;
}

export type RecentDeployRow =
	| { kind: 'deploy'; key: string; change: SnapshotChange }
	| { kind: 'quiet'; key: string; count: number; newestAt: string; oldestAt: string; changes: SnapshotChange[] };

/** Deploys newest first, with each run of deploys that changed nothing merged into one row. */
export function recentDeployRows(changes: readonly SnapshotChange[]): RecentDeployRow[] {
	const rows: RecentDeployRow[] = [];
	for (const change of changes) {
		if (changedSomething(change)) {
			rows.push({ kind: 'deploy', key: change.snapshotId, change });
			continue;
		}
		const last = rows.at(-1);
		if (last?.kind === 'quiet') {
			last.count += 1;
			last.oldestAt = change.publishedAt;
			last.changes.push(change);
		} else {
			rows.push({ kind: 'quiet', key: `quiet-${change.snapshotId}`, count: 1, newestAt: change.publishedAt, oldestAt: change.publishedAt, changes: [change] });
		}
	}
	return rows;
}

/** e.g. "3 deploys without changes · 7h–10h ago", or "1 deploy without changes · 2d ago". */
export function quietDeployLine(row: Extract<RecentDeployRow, { kind: 'quiet' }>, now: number): string {
	const newest = formatAgo(row.newestAt, now);
	const oldest = formatAgo(row.oldestAt, now);
	const when = newest === oldest ? newest : `${newest.replace(/ ago$/, '')}–${oldest}`;
	return `${plural(row.count, 'deploy')} without changes · ${when}`;
}

/** A commit hash as its first 7 characters; anything that isn't a full-length hash, such as a tag, as it is. */
export function shortRevision(revision: string): string {
	return /^[0-9a-f]{8,}$/i.test(revision) ? revision.slice(0, 7) : revision;
}

/** The fields of a published snapshot the change feed reads, as every host's server sends them. */
export type PublishedSnapshotWire = {
	snapshot_id: string;
	generation: number;
	git_revision?: string | null;
	git_dirty: boolean;
	git_author?: string | null;
	environment_hash: string;
	published_at: string;
	changes: { change_kind: string; subject_key: string; compiled_only?: boolean; detail?: string | null; columns?: { name: string; change_kind: string; detail: string }[] }[];
};

/** A run as the feed lists it under the deploy it ran on. */
export type FollowingRun<RunKind extends string = string> = SnapshotChange<string, RunKind>['followingRuns'][number] & { snapshotId: string | null; parentRunId: string | null };

/** How many runs of each deploy the feed lists. */
const FOLLOWING_RUNS = 8;

function opOf(kind: string): ChangeOp {
	return kind === 'added' || kind === 'removed' ? kind : 'changed';
}

/**
 * Publications newest first, as the change feed shows them: the nodes and roles each changed, what changed in each
 * changed node, and its environment. `kindOf` names a node key's kind from its prefix, and `environmentDetail` says
 * what an environment change covers in the host's words. Each deploy's runs are the listed runs pinned to its
 * snapshot, oldest first; `runs` comes newest first, as servers list them.
 */
export function toSnapshotChanges<Kind extends string, RunKind extends string>(
	wire: PublishedSnapshotWire[],
	runs: FollowingRun<RunKind>[],
	{ kindOf, environmentDetail }: { kindOf: (prefix: string) => Kind | null; environmentDetail: string }
): SnapshotChange<Kind, RunKind>[] {
	return wire.map((snapshot, index) => {
		const previous = wire[index + 1] ?? null;
		const environmentChanged = previous !== null && previous.environment_hash !== snapshot.environment_hash;
		const isRole = (key: string) => key.startsWith('role:');
		return {
			snapshotId: snapshot.snapshot_id,
			generation: snapshot.generation,
			previousGeneration: previous?.generation ?? null,
			gitRevision: snapshot.git_revision ?? null,
			gitDirty: snapshot.git_dirty,
			gitAuthor: snapshot.git_author ?? null,
			publishedAt: snapshot.published_at,
			nodes: snapshot.changes
				.filter((c) => !isRole(c.subject_key))
				.map((c) => ({
					key: c.subject_key,
					kind: kindOf(c.subject_key.split(':', 1)[0]),
					op: opOf(c.change_kind),
					formerKey: null,
					compiledOnly: c.compiled_only ?? false,
					detail: c.detail ?? '',
					columns: (c.columns ?? []).map((col) => ({ name: col.name, op: opOf(col.change_kind), detail: col.detail }))
				})),
			roles: snapshot.changes.filter((c) => isRole(c.subject_key)).map((c) => ({ role: c.subject_key.slice('role:'.length), op: opOf(c.change_kind) })),
			environment: environmentChanged ? { before: previous.environment_hash.slice(0, 12), after: snapshot.environment_hash.slice(0, 12), detail: environmentDetail } : null,
			followingRuns: runs
				.filter((r) => r.snapshotId === snapshot.snapshot_id && !r.parentRunId)
				.reverse()
				.slice(0, FOLLOWING_RUNS)
				.map(({ id, jobKey, kind, status, startedAt, queuedAt }) => ({ id, jobKey, kind, status, startedAt, queuedAt }))
		};
	});
}
