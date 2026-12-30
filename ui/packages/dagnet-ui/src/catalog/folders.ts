// Folders by what needs attention.

import { countStatus } from './build-status';
import type { CatalogNode, GroupStatus } from './types';

/** The union of job concurrency limits taken by jobs selecting each node, not hardware assigned to it. */
export function withJobConcurrencyLimits<T extends { key: string }>(nodes: T[], jobs: readonly { selection: string[]; job_concurrency_limits: { job_concurrency_limit: string }[] }[]): (T & { jobConcurrencyLimits?: string[] })[] {
	const byKey = new Map<string, Set<string>>();
	for (const job of jobs) {
		if (!job.job_concurrency_limits?.length) continue;
		for (const key of job.selection) {
			const jobConcurrencyLimits = byKey.get(key) ?? new Set<string>();
			for (const { job_concurrency_limit: jobConcurrencyLimit } of job.job_concurrency_limits) jobConcurrencyLimits.add(jobConcurrencyLimit);
			byKey.set(key, jobConcurrencyLimits);
		}
	}
	return byKey.size ? nodes.map((n) => {
		const jobConcurrencyLimits = byKey.get(n.key);
		return jobConcurrencyLimits ? { ...n, jobConcurrencyLimits: [...jobConcurrencyLimits].sort() } : n;
	}) : nodes;
}

/** One group per built node. Keep the keys for catalog links, including when two folders share a basename. */
export function buildGroups(nodes: readonly CatalogNode[]) {
	const built: CatalogNode[] = [];
	const paths: string[][] = [];
	const python: string[][] = [];
	for (const node of nodes) {
		if (node.kind === 'source') continue;
		const path = (node.group || node.folder).split('/');
		built.push(node);
		paths.push(path);
		if (path[0] === 'python') python.push(path);
	}
	const common = (paths: string[][]) => {
		let depth = 0;
		while (paths[0]?.[depth]) {
			for (const path of paths) if (path[depth] !== paths[0][depth]) return depth;
			depth++;
		}
		return depth;
	};
	const depth = common(paths);
	// SQLBuild normalises model folders but keeps a Python root. Split that root even in mixed projects.
	const sub = depth ? 0 : common(python);
	let labels: string[] = [];
	for (const p of paths) labels.push(!depth && p[0] === 'python' && p[sub] ? `python/${p[sub]}` : p[depth] || (depth ? '.' : 'Root'));
	let by: 'Folder' | 'Job concurrency limits' | 'Kind' = 'Folder';
	if (new Set(labels).size === 1) {
		by = 'Job concurrency limits';
		labels = built.map((n) => n.jobConcurrencyLimits?.join(', ') || 'No job concurrency limit');
		if (new Set(labels).size === 1) {
			by = 'Kind';
			labels = built.map((n) => n.kind);
		}
	}
	const groups = new Map<string, GroupStatus>();
	const byKey = new Map<string, string>();
	for (const [i, node] of built.entries()) {
		const group = labels[i];
		byKey.set(node.key, group);
		const counts = groups.get(group) ?? { group, total: 0, current: 0, changed: 0, behind: 0, failed: 0 };
		countStatus(counts, node);
		groups.set(group, counts);
	}
	return { by, byKey, groups: [...groups.values()].sort((a, b) => a.group.localeCompare(b.group)) };
}

/** Whether a folder has failed, changed or behind nodes. */
export function needsAttention(g: GroupStatus): boolean {
	return g.failed > 0 || g.changed > 0 || g.behind > 0;
}

/** Folders by what needs attention: most failed, then most changed, then most behind, then largest, then by name. */
export function sortFolders(groups: readonly GroupStatus[]): GroupStatus[] {
	return [...groups].sort(
		(a, b) => b.failed - a.failed || b.changed - a.changed || b.behind - a.behind || b.total - a.total || a.group.localeCompare(b.group)
	);
}

/** Folders the Overview's Build status card shows at most; the catalog's folder view lists them all. */
export const FOLDER_ROWS = 8;

/**
 * The Overview card's folders: at most `limit`, most urgent first, however many need attention (the
 * catalog's folder view lists them all), with how many there are and how many need attention.
 */
export function cappedFolders(groups: readonly GroupStatus[], limit = FOLDER_ROWS): { rows: GroupStatus[]; total: number; attention: number } {
	return { rows: sortFolders(groups).slice(0, limit), total: groups.length, attention: groups.filter(needsAttention).length };
}
