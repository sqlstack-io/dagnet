import { createRawSnippet } from 'svelte';
import { render } from 'svelte/server';
import { expect, it } from 'vitest';
import type { FolderRows } from './overview';
import Overview from './overview.svelte';

it('shows host content after the folder panel only on the full Overview', () => {
	const props = {
		error: null, partial: null, pending: false, to: (path: string) => path, now: 0, name: 'Orders', loaded: true,
		issues: [], handled: [], healthTone: '', latestText: '', latestHref: null, canAck: () => false,
		ackHelp: () => '', lapsedOf: () => null, acknowledgedLine: () => '', acknowledging: null,
		acknowledgeError: null, onacknowledge() {}, metricColumns: 1, timeline: null,
		metrics: createRawSnippet(() => ({ render: () => '<span>Orders</span>' })),
		folders: { rows: [], total: 0, attention: 0, allHref: '/catalog' },
		afterFolders: createRawSnippet(() => ({ render: () => '<section>Quality</section>' }))
	};
	expect(render(Overview, { props }).body).toMatch(/Build status[\s\S]*Quality/);
	const row = { group: 'Orders', href: '/orders', current: 25, total: 25, changed: 0, behind: 0, failed: 0 };
	const folders: FolderRows = {
		...props.folders, total: 2, rows: [{ ...row, excluded: { count: 6, label: 'not monitored' } }, { ...row, group: 'Stock' }],
		headingLink: { href: '/pipelines', label: 'Open pipelines' }, rowTitle: r => `Open ${r.group} pipeline`
	};
	const listing = render(Overview, { props: { ...props, folders } }).body;
	expect(listing).toContain('Open pipelines');
	expect(listing).toContain('Open Orders pipeline');
	expect(listing).toContain('25/25');
	expect(listing).toContain('6 not monitored');
	expect(render(Overview, { props: { ...props, folders: { ...folders, total: 1, rows: folders.rows.slice(0, 1) } } }).body).toContain('6 not monitored');
	const partial = { place: 'Orders', pages: [], otherLocations: false };
	expect(render(Overview, { props: { ...props, partial } }).body).not.toContain('Quality');
});
