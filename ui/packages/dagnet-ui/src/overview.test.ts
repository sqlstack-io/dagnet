import { createRawSnippet } from 'svelte';
import { render } from 'svelte/server';
import { expect, it } from 'vitest';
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
	const partial = { place: 'Orders', pages: [], otherLocations: false };
	expect(render(Overview, { props: { ...props, partial } }).body).not.toContain('Quality');
});
