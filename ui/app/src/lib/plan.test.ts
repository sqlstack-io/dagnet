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

it('shows selected resource amounts and only blocks a plan that needs them', async () => {
	const resources = { 'asset:orders': { gpu: 0.5, gpu_memory: '8Gi' } };
	post.mockResolvedValueOnce({ selection: ['asset:orders'], resources }).mockResolvedValueOnce({ selection: ['asset:items'] });
	const client = planClient(() => []);
	const open = (name: string) => client.planBuild({ locationId: 'shop' }, ['build', '--select', `job:${name}`]);
	expect((await open('daily')).plan).toMatchObject({ resources, blockedReason: expect.stringContaining('cannot run') });
	expect((await open('items')).plan).toMatchObject({ resources: {}, blockedReason: undefined });
});
