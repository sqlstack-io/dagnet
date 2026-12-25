// What a page reads again when the person asks for fresh data, such as with the top bar's Reconnect. The app sets
// where pages register it, once at its root, and a page registers it with `RefreshButton`.

import { getContext, setContext } from 'svelte';

/** Registers the page's refresh, or null when the page closes. */
export type PageRefresh = (refresh: (() => void) | null) => void;

const KEY = Symbol('page-refresh');

export const setPageRefreshHost = (register: PageRefresh) => setContext(KEY, register);

/** Where pages register their refresh; nowhere when the app keeps none. */
export const pageRefreshHost = (): PageRefresh => getContext<PageRefresh | undefined>(KEY) ?? (() => {});
