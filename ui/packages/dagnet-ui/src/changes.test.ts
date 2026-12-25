import { describe, expect, it } from 'vitest';
import { nodeChangeGroups, toSnapshotChanges, type FollowingRun, type NodeChange, type PublishedSnapshotWire } from './changes';

function snapshot(id: string, generation: number, environment: string, changes: [string, string][]): PublishedSnapshotWire {
	return {
		snapshot_id: id,
		generation,
		git_revision: generation === 2 ? 'a1b2c3d' : null,
		git_dirty: generation === 2,
		git_author: generation === 2 ? 'Avery Example' : null,
		environment_hash: environment,
		published_at: `2026-11-0${generation}T09:00:00Z`,
		changes: changes.map(([change_kind, subject_key]) => ({ change_kind, subject_key }))
	};
}

function run(id: string, snapshotId: string, queuedAt: string, parentRunId: string | null = null): FollowingRun {
	return { id, snapshotId, parentRunId, jobKey: 'orders', kind: 'job', status: 'success', startedAt: queuedAt, queuedAt };
}

const host = { kindOf: (prefix: string) => (prefix === 'asset' || prefix === 'check' ? prefix : null), environmentDetail: 'Dependencies or the dgn version changed' };

describe('change feed mapping', () => {
	const newest = snapshot('s-2', 2, 'env-bbbbbbbbbbbbbbbb', [
		['removed', 'step:stock'],
		['changed', 'asset:regions'],
		['added', 'role:analyst']
	]);
	const oldest = snapshot('s-1', 1, 'env-aaaaaaaaaaaaaaaa', [['added', 'asset:orders']]);
	// Runs are listed newest first, as the server returns them.
	const runs = [run('r-late', 's-2', '2026-11-02T11:00:00Z'), run('r-child', 's-2', '2026-11-02T10:30:00Z', 'r-early'), run('r-early', 's-2', '2026-11-02T10:00:00Z'), run('r-old', 's-1', '2026-11-01T10:00:00Z')];
	const [second, first] = toSnapshotChanges([newest, oldest], runs, host);

	it('splits roles from nodes and names each node kind through the host', () => {
		expect(second.nodes.map((n) => [n.op, n.key, n.kind])).toEqual([
			['removed', 'step:stock', null],
			['changed', 'asset:regions', 'asset']
		]);
		expect(second.roles.map((r) => [r.op, r.role])).toEqual([['added', 'analyst']]);
	});

	it('reports an environment change only against the previous publication, in the host words', () => {
		expect(second.environment).toEqual({ before: 'env-aaaaaaaa', after: 'env-bbbbbbbb', detail: 'Dependencies or the dgn version changed' });
		expect(second.previousGeneration).toBe(1);
		expect(first.environment).toBeNull();
		expect(first.previousGeneration).toBeNull();
	});

	it("lists each deploy's own top-level runs, oldest first", () => {
		expect(second.followingRuns.map((r) => r.id)).toEqual(['r-early', 'r-late']);
		expect(first.followingRuns.map((r) => r.id)).toEqual(['r-old']);
	});

	it('shows what changed in a changed node: a compiled-only change, its detail, and its columns', () => {
		const changed = {
			...snapshot('s-3', 3, 'env-bbbbbbbbbbbbbbbb', []),
			changes: [
				{ change_kind: 'changed', subject_key: 'asset:orders', compiled_only: true, detail: null, columns: [] },
				{ change_kind: 'changed', subject_key: 'asset:customers', compiled_only: false, detail: 'Code changed', columns: [{ name: 'email', change_kind: 'added', detail: 'VARCHAR' }] }
			]
		};
		const [deploy] = toSnapshotChanges([changed], [], host);
		expect(deploy.nodes.map((n) => [n.key, n.compiledOnly, n.detail, n.columns])).toEqual([
			['asset:orders', true, '', []],
			['asset:customers', false, 'Code changed', [{ name: 'email', op: 'added', detail: 'VARCHAR' }]]
		]);
	});

	it('keeps missing git facts empty instead of inventing them', () => {
		expect([second.gitRevision, second.gitAuthor, second.gitDirty]).toEqual(['a1b2c3d', 'Avery Example', true]);
		expect([first.gitRevision, first.gitAuthor]).toEqual([null, null]);
	});
});

describe('node change groups', () => {
	const change = (key: string, op: NodeChange['op'] = 'added'): NodeChange => ({ key, kind: null, op, formerKey: null, compiledOnly: false, detail: '', columns: [] });
	const noun = (kind: string, count: number) => (count === 1 ? kind : `${kind}s`);

	it('counts by change and kind, largest first, a key without a kind counted as the bare kind', () => {
		const nodes = [change('check:a'), change('asset:x'), change('asset:y'), change('plain'), change('asset:z', 'removed')];
		expect(nodeChangeGroups(nodes, noun, 'node')).toEqual([
			{ op: 'added', prefix: 'asset', count: 2, noun: 'assets' },
			{ op: 'removed', prefix: 'asset', count: 1, noun: 'asset' },
			{ op: 'added', prefix: 'check', count: 1, noun: 'check' },
			{ op: 'added', prefix: 'node', count: 1, noun: 'node' }
		]);
	});
});
