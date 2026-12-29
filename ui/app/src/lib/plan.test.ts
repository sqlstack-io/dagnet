import { expect, it, vi } from 'vitest';
import { planClient } from './plan';

const post = vi.hoisted(() => vi.fn());
vi.mock('$lib/run-page', () => ({ post }));
vi.mock('$lib/place.svelte', () => ({ place: { scope: { locationId: 'shop', target: 'local' }, snapshot: { name: 'review', snapshot_id: 'orders' } } }));
vi.mock('$lib/jobs', () => ({}));
vi.mock('$lib/snapshots', () => ({}));
vi.mock('$lib/runs', () => ({}));

it('rechecks the queue when reopening the same named snapshot plan', async () => {
	const answer = { selection: ['orders'], snapshot_id: 'orders', generation: 3 };
	post.mockResolvedValueOnce({ ...answer, joins: 'waiting' }).mockResolvedValueOnce({ ...answer, joins: null });
	const open = () => planClient(() => []).planBuild({ locationId: 'shop' }, ['build', '--select', 'job:daily']);
	expect((await open()).plan?.joins).toBe('waiting');
	expect((await open()).plan?.joins).toBeNull();
});

it('blocks impossible device requests but allows busy capable workers', async () => {
	const resources = { 'asset:orders': { gpu: 0.5, gpu_memory: '8Gi', selector: { 'gpu.model': ['T4', 'L4'] }, extra: { fpga: 1 } } };
	post.mockResolvedValueOnce({ selection: ['asset:orders'], resources, unplaceable: ['asset:orders'] }).mockResolvedValueOnce({ selection: ['asset:items'] });
	const client = planClient(() => []);
	const open = (name: string) => client.planBuild({ locationId: 'shop' }, ['build', '--select', `job:${name}`]);
	expect((await open('daily')).plan).toMatchObject({
		resources: { 'asset:orders': expect.stringMatching(/GPU: 0.5 · GPU memory: 8Gi · gpu.model: T4 or L4 · fpga: 1.*request gpu=1/s) },
		blockedReason: expect.stringContaining('No worker')
	});
	expect((await open('items')).plan).toMatchObject({ resources: {}, blockedReason: undefined });
	for (const request of [{ gpu: 1 }, { extra: { fpga: 1 } }]) {
		post.mockResolvedValueOnce({ selection: ['asset:orders'], resources: { 'asset:orders': request } });
		expect((await open('daily')).plan?.blockedReason).toBeUndefined();
	}
	post.mockResolvedValueOnce({ selection: ['asset:orders'], resources: { 'asset:orders': { cpu: 1, memory: '256Mi' } }, unplaceable: [] });
	expect((await open('daily')).plan).toMatchObject({ resources: { 'asset:orders': 'CPU: 1 · Memory: 256Mi' }, blockedReason: undefined });
});
