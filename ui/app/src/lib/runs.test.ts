import { expect, it, vi } from 'vitest';
import { watchChanges } from './runs';

vi.mock('$lib/person.svelte', () => ({ person: {} }));
vi.mock('$lib/run-page', () => ({ cancelRun: vi.fn() }));

it('releases deferred reads once if the feed opens but fails before its first all', () => {
	const page = Object.assign(new EventTarget(), { hidden: true });
	vi.stubGlobal('document', page);
	let feed!: EventSource;
	vi.stubGlobal('EventSource', class extends EventTarget {
		constructor() { super(); feed = this as unknown as EventSource; }
		close() {}
	});
	const signal = vi.fn();
	const stop = watchChanges({ locationId: 'orders', target: 'dev' }, signal);
	try {
		page.hidden = false;
		page.dispatchEvent(new Event('visibilitychange'));
		feed.onopen?.(new Event('open'));
		feed.onerror?.(new Event('error'));
		feed.onerror?.(new Event('error'));
		expect(signal.mock.calls).toEqual([['all']]);
	} finally {
		stop();
		vi.unstubAllGlobals();
	}
});
