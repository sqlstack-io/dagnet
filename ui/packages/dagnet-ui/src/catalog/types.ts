// The catalog node the lineage, catalog and node views draw: what both products list for each node of a
// snapshot, with the build state their servers report. Fields a server doesn't report are null, which the
// views read as "not reported" rather than as absent.

import type { CheckCounts, NodeOutcome } from '../runs';

/**
 * Why a node is stale, as the server works it out from the snapshot and the builds it recorded.
 */
export type StaleReason =
	/** The node's own definition differs from what was last built in this target. */
	| { reason: 'changed'; change: 'definition' | 'compiled'; detail: string; since: string }
	/** An upstream definition changed since this node's last build, so the next build would differ. */
	| { reason: 'changed_upstream'; upstream: string[]; since: string }
	/** Upstream nodes have newer data than this node's last build. */
	| { reason: 'behind'; upstream: string[]; detail: string; since: string };

/** Where a node stands, as the server works it out once for every page. */
export type NodeBuildStatus = 'current' | 'changed' | 'behind' | 'failed' | 'not_built' | 'source';

export type CatalogNode = {
	/**
	 * Set by a page following a run: the node's state in that run, which outranks its last build. A run's
	 * own graph also marks the nodes it skipped, is waiting on, or never ran.
	 */
	liveStatus?: 'run' | 'ok' | 'warn' | 'fail' | 'skip' | 'wait' | 'notrun';
	key: string;
	/** The product's node kind, such as `table` or `asset`; `source`, `loader` and `seed` get the views' special cases. */
	kind: string;
	/** The kind as the node's card and inspector name it, such as `incremental · merge` or `asset`. */
	kindLine: string;
	/** Which of the host's node icons the node shows (`CatalogVocabulary.icons`). */
	icon: string;
	/** The folder the node lives in, as the product's project layout groups it, such as `marts/core`. */
	folder: string;
	/** Null when the server does not report groups. */
	group: string | null;
	jobConcurrencyLimits?: string[];
	tags: string[];
	description: string;
	path: string;
	upstream: string[];
	columnCount: number;
	/** The latest build attempt's outcome. */
	lastOutcome: NodeOutcome | null;
	/** Null when the server does not report staleness; it is then unknown, not absent. */
	stale: StaleReason[] | null;
	/** Sources only. */
	sourceFreshness: { status: 'pass' | 'warn' | 'error' | null; loadedAt: string | null } | null;
	/** Null when the server does not report check counts. */
	checks: CheckCounts | null;
	/** The server's one status for the node; null until its state is read. */
	status: NodeBuildStatus | null;
	/** When the status was reached; null when not built. */
	statusAt: string | null;
};

/** A folder's build state, as Overview and the folder tree count it. */
export type GroupStatus = { group: string; total: number; current: number; changed: number; behind: number; failed: number };

/** How a column reaches a downstream column. */
export type ColumnLens = 'raw' | 'passthrough' | 'rename' | 'transform';

/** A node's column lineage: the columns of the nodes it reaches, and edges between `node.column` pairs, upstream first. */
export type ColumnLineage = {
	models: { id: string; name: string; kind: string; status: 'ok' | 'fail' | 'warn' | 'stale' | 'src' | 'none'; columns: { name: string; type: string }[] }[];
	/** `model.column` pairs from upstream to downstream, with an optional label naming the transform, such as `Cast`. */
	edges: [string, string, ColumnLens, string?][];
	/** Each model's source text, where the product has one to show. */
	sql: Record<string, string>;
	/** The defining expression of each column, per model, and where it starts in the model's `sql`, in characters. */
	expressions: Record<string, Record<string, { text: string; at: number }>>;
};
