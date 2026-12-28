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
