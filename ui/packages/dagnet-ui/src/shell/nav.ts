import type { NavigationItem } from '../sidebar.svelte';
import { hasAnyCapability } from './capabilities';

/**
 * `loads` is the client method the page cannot work without; the entry hides when the server lacks it.
 * `wholeTarget` pages list the selected target, which needs view on every node in it.
 */
export type NavItem<Counts, Method extends string, Capability extends string> = NavigationItem<Counts> & { loads: Method; requires?: readonly Capability[]; wholeTarget?: true };
/** `settings` groups are drawn only on Settings' pages, where the sidebar swaps to Settings' own nav. */
export type NavGroup<Item> = { section: string | null; items: Item[]; requires?: readonly string[]; settings?: true };

/** Pages outside the navigation, by path, for what an outage calls them. */
export type OtherPages = readonly (readonly [RegExp, string])[];

/**
 * An app's navigation: its groups as written, the pages it names outside them, and `shown`, the app's
 * own reasons to hide an entry, such as a page that needs something of the selected location.
 */
export function navigation<Counts, Method extends string, Capability extends string, Item extends NavItem<Counts, Method, Capability>, Context = undefined>(
	nav: readonly NavGroup<Item>[],
	otherPages: OtherPages,
	shown: (item: Item, context: Context | undefined) => boolean = () => true
) {
	type Client = { supports(method: Method): boolean };

	const entry = (path: string): Item | undefined =>
		nav
			.flatMap((g) => g.items)
			.filter((i) => (i.href === '/' ? path === '/' : path === i.href || path.startsWith(`${i.href}/`)))
			.sort((a, b) => b.href.length - a.href.length)[0];

	/** Entries the person may use and the server can load; groups left empty disappear. */
	function visibleNav(client: Client, capabilities: readonly Capability[], context?: Context): NavGroup<Item>[] {
		return nav
			.filter((g) => !g.requires || hasAnyCapability<string>(capabilities, g.requires))
			.map((g) => ({ ...g, items: g.items.filter((i) => client.supports(i.loads) && shown(i, context) && (!i.requires || hasAnyCapability(capabilities, i.requires))) }))
			.filter((g) => g.items.length > 0);
	}

	/** Pages that don't list the selected target, so a person with view on only part of it can still use them. */
	function pagesBeyondTarget(client: Client, capabilities: readonly Capability[]): Item[] {
		return visibleNav(client, capabilities)
			.flatMap((g) => g.items)
			.filter((i) => !i.wholeTarget);
	}

	/** Whether the server can load the page at `path`; pages outside the navigation are not gated here. */
	function pageAvailable(client: Client, path: string): boolean {
		const item = entry(path);
		return !item || client.supports(item.loads);
	}

	/** What the person asked for, as a page name: "Runs" for a run, "This page" outside the navigation. */
	function pageLabel(path: string): string {
		return entry(path)?.label ?? otherPages.find(([pattern]) => pattern.test(path))?.[1] ?? 'This page';
	}

	return { visibleNav, pagesBeyondTarget, pageAvailable, pageLabel };
}
