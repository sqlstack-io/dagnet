import { expect, it, vi } from 'vitest';
import { preparingSpan } from '@sqlstack/dagnet-ui/run-tree/preparing';
import { PREPARATION } from './run-log.svelte';
import type { DagEvent } from './run-page';

vi.mock('$lib/app', () => ({ to: (path: string) => path }));
vi.mock('$lib/place.svelte', () => ({ place: {} }));

it('stops preparation when a worker finishes before starting a node, without stopping its sibling', () => {
	const event = (runId: string, type: string, ms: number): DagEvent => ({
		id: `${runId}-${type}`, runId, type, occurredAt: new Date(ms).toISOString(),
		nodeKey: null, message: null, producer: null, outcome: type === 'run_finished' ? 'failed' : null
	});
	const events = [event('orders', 'run_started', 1000), event('items', 'run_started', 1500), event('orders', 'run_finished', 2000)];
	const group = PREPARATION.preparations(events, [], new Set(['orders', 'items']));
	const now = () => 19000;
	expect(preparingSpan(group.get('orders')!, now)).toMatchObject({ live: false, end: 2000 });
	expect(preparingSpan(group.get('items')!, now)).toMatchObject({ live: true, end: 19000 });
	expect(preparingSpan(PREPARATION.preparation(events, 'orders', [])!, now)).toMatchObject({ live: false, end: 2000 });
});
