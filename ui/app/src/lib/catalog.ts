import { withJobConcurrencyLimits } from '@sqlstack/dagnet-ui/catalog/folders';
// The current snapshot's nodes as the shared catalog and lineage views draw them: each asset, check and sink with its
// file, description, declared columns and its newest outcome, read from `dgn server`'s nodes and node states.
import BoxIcon from '@lucide/svelte/icons/box';
import SendIcon from '@lucide/svelte/icons/send';
import ShieldCheckIcon from '@lucide/svelte/icons/shield-check';
import { staleReasons, staleStatus } from '@sqlstack/dagnet-ui/catalog/staleness';
import type { CatalogNode, NodeBuildStatus } from '@sqlstack/dagnet-ui/catalog/types';
import type { CatalogVocabulary } from '@sqlstack/dagnet-ui/catalog/vocabulary';
import type { CheckCounts, NodeOutcome } from '@sqlstack/dagnet-ui/runs';
import type { components } from '@sqlstack/dagnet-ui/schema';
import { createResource } from '$lib/resource.svelte';
import { read } from '$lib/runs';
import { place } from '$lib/place.svelte';
import { namedProject } from '$lib/snapshots';

type Wire = components['schemas'];
type Scope = { locationId: string; target: string };

/** A catalog node with what DagNet declares beyond the shared fields. */
export type AssetCatalogNode = CatalogNode & {
	definitionHash?: string;
	columns: Wire['DeclaredColumn'][];
	columnLineage: Record<string, Wire['ColumnRef'][]>;
	/** The run that last built it. */
	runId: string | null;
};

const KINDS = ['asset', 'sink', 'check'];
const PLURAL: Record<string, string> = { asset: 'Assets', sink: 'Sinks', check: 'Checks' };

export const VOCABULARY: CatalogVocabulary = {
	icons: { default: BoxIcon, asset: BoxIcon, sink: SendIcon, check: ShieldCheckIcon },
	kindOrder: KINDS,
	kindPlural: (kind) => PLURAL[kind] ?? `${kind}s`,
	// `dgn build -s` has no path selector, so a folder is selected by its nodes' names.
	pathSelects: () => false,
	dirOfFolder: (folder) => folder,
	selectorOf: (key) => key
};

/** The catalog's kind tabs: every kind is a tab of its own. */
export const KIND_TABS = {
	ids: KINDS,
	of: (kind: string) => kind,
	label: (id: string) => PLURAL[id] ?? id,
	parse: (value: string | null) => (value && KINDS.includes(value) ? value : null)
};

const base = (scope: Scope) => `/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}`;

const kindOf = (key: string) => key.slice(0, Math.max(0, key.indexOf(':')));

/** The folder a node's file sits in, or its kind's when it declares no file. */
function folderOf(path: string | null | undefined, kind: string): string {
	const slash = path?.lastIndexOf('/') ?? -1;
	return slash > 0 ? path!.slice(0, slash) : `${kind}s`;
}

function statusOf(state: Wire['AssetNodeState'] | undefined): { status: NodeBuildStatus; outcome: NodeOutcome | null } {
	if (!state) return { status: 'not_built', outcome: null };
	if (state.status === 'failed') return { status: 'failed', outcome: 'failed' };
	if (state.status === 'success' || state.status === 'warn') return { status: 'current', outcome: state.status };
	return { status: 'not_built', outcome: state.status === 'skipped' ? 'skipped' : null };
}

/** The nodes and their newest outcomes as catalog nodes, sorted by name. */
export function toCatalogNodes(nodes: readonly Wire['AssetNode'][], states: Readonly<Record<string, Wire['AssetNodeState']>>): AssetCatalogNode[] {
	const stale = staleReasons(nodes, states);
	// Each asset's checks, counted by their latest outcome; a check not yet run counts towards the total only.
	const checksOn = new Map<string, CheckCounts>();
	for (const c of nodes.filter((node) => node.check)) {
		for (const key of c.depends_on) {
			const counts = checksOn.get(key) ?? { total: 0, passing: 0, warning: 0, failing: 0 };
			const status = states[c.key]?.status;
			counts.total += 1;
			if (status === 'success') counts.passing += 1;
			else if (status === 'warn') counts.warning += 1;
			else if (status === 'failed') counts.failing += 1;
			checksOn.set(key, counts);
		}
	}
	return nodes
		.map((n) => {
			const kind = kindOf(n.key);
			const state = states[n.key];
			const reasons = stale.get(n.key) ?? [];
			const { status: built, outcome } = statusOf(state);
			const status: NodeBuildStatus = built === 'current' ? staleStatus(reasons) : built;
			return {
				key: n.key,
				definitionHash: n.definition_hash,
				kind,
				kindLine: kind,
				icon: kind,
				folder: folderOf(n.path, kind),
				group: null,
				tags: n.tags,
				description: n.description ?? '',
				path: n.path ?? '',
				upstream: n.depends_on,
				columnCount: n.columns?.length ?? 0,
				lastOutcome: outcome,
				stale: reasons,
				sourceFreshness: null,
				checks: checksOn.get(n.key) ?? { total: 0, passing: 0, warning: 0, failing: 0 },
				status,
				statusAt: state?.ended_at ?? null,
				columns: n.columns ?? [],
				columnLineage: n.column_lineage ?? {},
				runId: state?.run_id ?? null
			} satisfies AssetCatalogNode;
		})
		.sort((a, b) => a.key.slice(a.kind.length).localeCompare(b.key.slice(b.kind.length)) || a.kind.localeCompare(b.kind));
}

export async function listCatalog(scope: Scope): Promise<AssetCatalogNode[]> {
	if (place.snapshot) {
		const { nodes, states, jobs } = await namedProject(scope, place.snapshot.name);
		return withJobConcurrencyLimits(toCatalogNodes(nodes, states), jobs);
	}
	const [nodes, states, jobs] = await Promise.all([
		read<Wire['AssetNode'][]>(`${base(scope)}/nodes`),
		read<{ states: Record<string, Wire['AssetNodeState']> }>(`${base(scope)}/node-states`),
		read<Wire['JobRecord_AssetDocument'][]>(`${base(scope)}/jobs`).catch(() => [])
	]);
	return withJobConcurrencyLimits(toCatalogNodes(nodes, states.states), jobs);
}

/**
 * The chosen location's catalog, read again when its snapshot or runs change. `listing` is the same nodes: DagNet
 * reads nodes and states together, so a new listing is any new read. Create it while a component starts.
 */
export function useCatalog() {
	const catalog = createResource(listCatalog, ['snapshot', 'runs']);
	return {
		get data() {
			return catalog.data;
		},
		get error() {
			return catalog.error;
		},
		get loading() {
			return catalog.loading;
		},
		get listing() {
			return catalog.data;
		},
		refresh: catalog.refresh
	};
}
