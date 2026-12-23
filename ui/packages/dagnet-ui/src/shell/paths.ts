/** The parts of a row that do their own thing when clicked, such as a link to another page. */
const ROW_CONTROL = 'a, button, input, label, [data-control]';

/**
 * Links for an app served under `base`: empty when a server serves it at its root, or a prefix such as `/demo`.
 * `goto` is the app router's navigation, so a row click stays inside the app.
 */
export function appPaths(base: string, goto: (address: string) => unknown) {
	/** An app path, such as `/runs/42`, as the address to link to. */
	const to = (path: string): string => `${base}${path}`;

	/** The app path of an address's pathname, without the path the app is served under. */
	const appPath = (pathname: string): string => (pathname.startsWith(`${base}/`) ? pathname.slice(base.length) : pathname);

	/**
	 * Opens the page a table row stands for, in a new tab with Ctrl, ⌘ or the middle button. A click on
	 * a link or control in the row is left to it, so links keep the router's in-app navigation.
	 */
	function openRow(e: MouseEvent, path: string): void {
		if ((e.target as Element).closest(ROW_CONTROL)) return;
		if (e.metaKey || e.ctrlKey || e.button === 1) window.open(to(path), '_blank', 'noopener');
		else void goto(to(path));
	}

	return { to, appPath, openRow };
}
