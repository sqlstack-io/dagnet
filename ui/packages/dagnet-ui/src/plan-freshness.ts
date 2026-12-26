// How fresh a preview's plan is: planned from the server's synced copy of the warehouse metadata, and how old that
// copy is, or planned against the live warehouse. Pure.

import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';

/** The synced copy a preview was planned from. */
export type SyncedCopy = {
	/** When the copy last finished syncing; null while some table it reads had not synced yet. */
	syncedAt: string | null;
	/** What the copy can't answer, which the run finds out when it plans again, live. */
	unknownUntilRun: readonly string[];
};

/** A preview's freshness, as the line beside it shows it. */
export type Freshness = { label: string; title: string; unknown: { label: string; title: string } | null };

const RUN_PLANS_LIVE = 'The run plans again, live, before it changes anything.';

/** The line for a preview planned from `copy`, or against the live warehouse when `copy` is null. */
export function freshnessOf(copy: SyncedCopy | null, now: number): Freshness {
	if (!copy) return { label: 'Live', title: 'Planned against the live warehouse.', unknown: null };
	const label = copy.syncedAt ? `As of ${formatAgo(copy.syncedAt, now)}` : 'Copy not fully synced';
	const title = copy.syncedAt
		? `Planned from the server's synced copy of the warehouse, as of ${formatStamp(copy.syncedAt)}. ${RUN_PLANS_LIVE}`
		: `Planned from the server's synced copy of the warehouse, which some tables this plan reads had not synced to yet, so it can show a change as new or miss one. ${RUN_PLANS_LIVE}`;
	const items = copy.unknownUntilRun;
	const unknown = items.length ? { label: `${items.length} unknown until run`, title: `The synced copy can't tell: ${items.join(', ')}. ${RUN_PLANS_LIVE}` } : null;
	return { label, title, unknown };
}
