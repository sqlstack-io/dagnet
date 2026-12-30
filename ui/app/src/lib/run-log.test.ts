import { expect, it, vi } from 'vitest';
import { preparingSpan } from '@sqlstack/dagnet-ui/run-tree/preparing';
import { PREPARATION, failureOutput, retryRefusals } from './run-log.svelte';
import type { DagEvent } from './run-page';

vi.mock('$lib/app', () => ({ to: (path: string) => path }));
vi.mock('$lib/place.svelte', () => ({ place: {} }));

it('keeps the failure of an asset named Build separate from the command summary', () => {
	const node = { runId: 'orders', nodeKey: 'asset:Build', status: 'failed' } as const;
	const summary = { stream: 'stderr', text: 'Build failed: Python assets failed.' };
	const output = [{ stream: 'stderr', text: 'Build failed: Missing order number' }, summary];
	expect(failureOutput([node], [{ id: 'orders', output }]).get('orders/asset:Build')?.message).toBe('Missing order number');
	expect(failureOutput([node], [{ id: 'orders', output: [summary] }]).size).toBe(0);
});

it('quotes only the current failed retry node’s complete refusal from Output', () => {
	const attempt = { id: 'new', status: 'failed', parentRunId: 'group', rerunOfRunId: 'old' } as const;
	const node = { runId: 'new', nodeKey: 'check:counted', status: 'failed' } as const;
	const message = "The group retry cannot read its rebuilt result for 'orders'. Start a new group run to rebuild the missing input.";
	const line = { stream: 'stdout', text: `counted fail ${message}` };
	const logs = [{ id: 'new', output: [line] }];
	expect(retryRefusals([attempt], [node], logs).get('new')).toEqual({ nodeKey: node.nodeKey, prefix: 'counted fail', message });
	expect(retryRefusals([attempt], [{ ...node, status: 'success' }], logs).size).toBe(0);
	expect(retryRefusals([{ ...attempt, rerunOfRunId: null }], [node], logs).size).toBe(0);
	expect(retryRefusals([attempt], [node, { ...node, runId: 'old' }], [
		{ id: 'old', output: [line] },
		{ id: 'new', output: [{ ...line, text: `other fail ${message}` }, { ...line, text: `${line.text} extra` }] }
	]).size).toBe(0);
});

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
