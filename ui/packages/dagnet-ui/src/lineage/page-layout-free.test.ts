// A page draws graphs through GraphFlow and lays them out in the layout worker, so nothing GraphFlow imports may
// reach the layout library: a bundler would put it, and every layout export a chunk uses, in the page's scripts.
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { expect, it } from 'vitest';

const SRC = new URL('../', import.meta.url).pathname;
const KIT = new URL('../../../ui-kit/src/', import.meta.url).pathname;

/** The modules `file` imports for their values, not only their types. */
function valueImports(file: string): string[] {
	const source = readFileSync(file, 'utf8');
	return [...source.matchAll(/^import\s+(?!type\b)[^;]*?from\s+'([^']+)'/gm)].map((m) => m[1]);
}

function resolved(from: string, spec: string): string | null {
	const base = spec.startsWith('.') ? join(dirname(from), spec) : spec.startsWith('@sqlstack/ui-kit/') ? join(KIT, spec.slice('@sqlstack/ui-kit/'.length)) : null;
	if (!base) return null;
	return [base, `${base}.ts`, `${base}.svelte.ts`].find((path) => existsSync(path) && !path.endsWith('/')) ?? null;
}

/** Every package `entry` reaches through value imports. */
export function reachedPackages(entry: string): Set<string> {
	const seen = new Set<string>();
	const packages = new Set<string>();
	const visit = (file: string) => {
		if (seen.has(file)) return;
		seen.add(file);
		for (const spec of valueImports(file)) {
			const next = resolved(file, spec);
			if (next) visit(next);
			else packages.add(spec);
		}
	};
	visit(entry);
	return packages;
}

it('GraphFlow reaches no layout code', () => {
	expect([...reachedPackages(join(SRC, 'lineage/graph-flow.svelte.ts'))].filter((spec) => spec.includes('dagre'))).toEqual([]);
});

it('the layout worker does', () => {
	expect([...reachedPackages(join(SRC, 'lineage/layout.worker.ts'))]).toContain('@dagrejs/dagre');
});
