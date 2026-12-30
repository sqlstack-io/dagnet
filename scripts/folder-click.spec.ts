import { expect, test } from '@playwright/test';
import { FakeControl } from './support/fake-control';

test('the Folders control leaves the next job folder clickable after a group expands', async ({ page }) => {
	const folders = ['orders', 'billing', 'customers', 'inventory', 'fulfillment', 'products', 'support', 'finance'];
	const key = (i: number) => `wh_${folders[i % 8]}_${Math.floor(i / 8)}_job`;
	// The server lists jobs by dependency level, then name. Each job waits on the
	// job five places earlier and the previous job in its own folder.
	const jobs = Array.from({ length: 48 }, (_, i) => ({
		level: Math.floor(i / 5), folder: folders[i % 8] + (i % 8 === 1 && i >= 32 ? '/close' : ''),
		key: key(i), kind: 'job' as const, concurrency: null, limit: 4,
		waitsFor: [i - 8, i - 5].filter(j => j >= 0).map(key).sort()
	})).sort((a, b) => a.level - b.level || a.key.localeCompare(b.key));
	const group = { key: 'warehouse_job_group', kind: 'job_group' as const, concurrency: null, limit: 4 };
	const fake = new FakeControl({ shop: { jobs: [...jobs, group] } });
	const run = fake.startGroupRun(group.key, 1);
	await fake.install(page);
	await page.route('**/preferences/job_graph_folders', route => route.fulfill({ status: 204 }));
	await page.route(/\/jobs(\?|$)/, route => route.fulfill({ json: jobs.map((job, i) => ({
		job_key: job.key, kind: job.kind, description: job.key, selection: Object.keys(run.members[i]?.nodes ?? {}), pools: [],
		concurrency: null, resolved_concurrency: { limit: 4 }, overlap: 'queue', work: { command: 'build', clone_from: null },
		declared_at: { path: `jobs/warehouse/${job.folder}/${job.key}.toml`, line: 1 }
	})) }));
	await page.setViewportSize({ width: 1600, height: 1000 });
	await page.goto(`/runs/${run.id}`);
	await page.getByRole('tab', { name: 'Graph' }).click();
	await expect(page.locator('.svelte-flow__node-member')).toHaveCount(48);
	await page.getByRole('button', { name: 'Folders', exact: true }).click();
	await expect(page.locator('.svelte-flow__node-jobFolder')).toHaveCount(8);
	for (const folder of ['orders', 'billing']) {
		const card = page.locator(`.svelte-flow__node-jobFolder[data-id$="/${folder}"]`);
		await expect(page.locator('.graph-canvas.moving, .graph-canvas.laying')).toHaveCount(0);
		await card.click({ timeout: 5000 });
		await expect(card).toHaveCount(0);
	}
});
