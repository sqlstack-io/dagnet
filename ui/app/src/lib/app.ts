import { goto } from '$app/navigation';
import { resolve } from '$app/paths';
import { isUnsupported } from '@sqlstack/dagnet-ui/api-errors';
import { HealthState } from '@sqlstack/dagnet-ui/health.svelte';
import { anonymousHealth } from '@sqlstack/dagnet-ui/shell/health-reads';
import { appPaths } from '@sqlstack/dagnet-ui/shell/paths';
import { signIn } from '@sqlstack/dagnet-ui/shell/session';

export const PRODUCT = 'DagNet';

/** Links inside the app, under the path `dgn server` serves it at. */
export const { to, appPath } = appPaths(resolve('/').replace(/\/$/, ''), goto);

/** The server's health, which anyone may read. */
export const health = new HealthState(isUnsupported, PRODUCT);
export const healthReads = anonymousHealth();

export const { keysOnly, loginWithPassword } = signIn();

/** Opens a list row's page; a click on a control inside the row acts on its own, and a modified click opens a new tab. */
export function openRow(event: MouseEvent, path: string) {
	if ((event.target as Element).closest('a, button, input, label, [data-control]')) return;
	if (event.metaKey || event.ctrlKey || event.button === 1) window.open(to(path), '_blank', 'noopener');
	else void goto(to(path));
}
