// What the shared node page shows of one node beyond its catalog entry: its columns, the checks on it and the
// builds that ran it, as each product's host reads them. Fields a product does not report are null.

import type { CheckOutcome } from '../checks';

/** A column the node declares or its server read from the warehouse. */
export type NodeColumn = {
	name: string;
	/** Null when the declaration gives no type. */
	type: string | null;
	/** Null when not reported. */
	nullable: boolean | null;
	description: string;
	/** The audits attached to the column; null when the product attaches none. */
	audits: string[] | null;
};

/** How the product names a check's attribute, with a tooltip explaining it. */
export type NodeCheckFact = { label: string; help?: string };

/** One check on the node with its newest result; `outcome` is null when it has never run. */
export type NodeCheck = {
	key: string;
	name: string;
	column: string | null;
	outcome: CheckOutcome | null;
	severity: string | null;
	scope: NodeCheckFact | null;
	mode: NodeCheckFact | null;
	/** Its newest result as a number of violations or a measurement; empty when it has none. */
	result: string;
	checkedAt: string | null;
	/** The check's page; null when it has none. */
	href: string | null;
};

/** One build of the node. */
export type NodeRun = {
	key: string;
	/** How the build ended, or that it is still running, in the product's words. */
	status: { label: string; tone: string };
	/** Draws `message` as an error. */
	failed: boolean;
	/** Why it failed or was skipped. */
	message: string | null;
	/** The run's page and the name it is shown by; null for a build the server only knows by a fingerprint. */
	run: { href: string; label: string } | null;
	/** What the page shows instead of a run, such as `CLI · 3f2a9c1`, with its tooltip. */
	noRun: NodeCheckFact | null;
	jobKey: string | null;
	rows: number | null;
	durationMs: number | null;
	startedAt: string | null;
};
