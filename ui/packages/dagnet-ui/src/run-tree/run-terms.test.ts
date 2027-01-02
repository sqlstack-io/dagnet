import { describe, expect, it } from 'vitest';
import type { Run, RunNode } from '../runs';
import { groupNodeRows } from './members';
import { runTerms, suggestTerms } from './run-terms';
import { FOLDERLESS_BELOW } from './run-tree';

const job = (id: string) => ({ id, jobKey: id, memberAttempt: null, rerunOfRunId: null, parentRunId: 'group' }) as unknown as Run;
const node = (runId: string, name: string, status: RunNode['status']) => ({ runId, nodeKey: `asset:${name}`, status }) as RunNode;
type File = { path: string; tags?: readonly string[] };
const folderOf = (c: File) => c.path.split('/').slice(0, -1).join('/');

describe("a group run's terms", () => {
	it('counts each node once, with the outcome the header counts, not the first row read', () => {
		const jobs = [job('orders'), job('finance')];
		// The group's own rows come first, as the page reads them; a job holds both nodes.
		const nodes = [node('group', 'margin', 'pending'), node('group', 'revenue', 'pending'), node('orders', 'revenue', 'success'), node('finance', 'revenue', 'failed'), node('orders', 'margin', 'success')];
		const terms = runTerms<File>(nodes, groupNodeRows(jobs, nodes), [], () => undefined, 'group', false, folderOf);
		expect(terms.filter((t) => t.kind === 'state' || t.kind === 'run').map((t) => `${t.value}=${t.count}`)).toEqual(['failed=1', 'built=1', 'failed:group=1', 'run:group=2']);
	});

	it("takes tags from the catalog, and folders from the host only for a job big enough to show them", () => {
		const nodes = (n: number) => Array.from({ length: n }, (_, i) => node('r', `a${i}`, 'success'));
		const fileOf = (key: string): File => {
			const i = Number(key.slice('asset:a'.length));
			return { path: i % 3 ? `python/shop/a${i}.py` : `python/ops/a${i}.py`, tags: i < 2 ? ['daily'] : [] };
		};
		const terms = (n: number) => {
			const all = nodes(n);
			return runTerms<File>(all, all, [], fileOf, 'r', false, folderOf).filter((t) => t.kind === 'folder' || t.kind === 'tag').map((t) => `${t.kind}:${t.value}=${t.count}`);
		};
		expect(terms(FOLDERLESS_BELOW - 1), 'below the limit the tree shows no folders').toEqual(['tag:daily=2']);
		// Each folder name counts every node under it: 17 of 50 live in ops, 33 in shop, all 50 under python.
		expect(terms(50)).toEqual(['folder:ops=17', 'folder:python=50', 'folder:shop=33', 'tag:daily=2']);
		expect(terms(16)).toEqual(['folder:ops=6', 'folder:python=16', 'folder:shop=10', 'tag:daily=2']);
		expect(suggestTerms(runTerms<File>(nodes(50), nodes(50), [], fileOf, 'r', false, folderOf), 'sho', ['folder']).flatMap((g) => g.items.map((i) => i.value))).toEqual(['shop']);
	});
});
