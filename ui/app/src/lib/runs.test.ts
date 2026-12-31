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
		signal.mockClear();
		const emit = (lastEventId: string, topic?: string) => feed.dispatchEvent(
			new MessageEvent(topic ? 'changed' : 'keepalive', { lastEventId, data: JSON.stringify({ topic }) })
		);
		feed.onopen?.(new Event('open'));
		emit('1:1', 'all');
		emit('1:2');
		emit('1:3', 'runs');
		emit('1:5');
		emit('1:4', 'runs');
		emit('1:6', 'checks');
		emit('2:7', 'runs');
		feed.onopen?.(new Event('open'));
		emit('1:1', 'all');
		expect(signal.mock.calls.map(([topic]) => topic)).toEqual(['all', 'runs', 'all', 'checks', 'all', 'all']);
	} finally {
		stop();
		vi.unstubAllGlobals();
	}
});
