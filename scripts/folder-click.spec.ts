import { expect, test, type Locator } from '@playwright/test';
import { FakeControl } from './support/fake-control';
import { scaleOf } from './zoom';

// Locator clicks can scroll a clipped target into view or find an uncovered edge.
// Check the actual pointer target at the centre before sending a mouse click.
async function press(target: Locator) {
	const page = target.page();
	await expect(target).toBeVisible();
	await expect(page.locator('.graph-canvas:is(.moving,.laying,.unfitted)')).toHaveCount(0);
	await expect.poll(() => target.evaluate(el => {
		const r = el.getBoundingClientRect();
		const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
		return el.contains(hit) ? 'target' : hit?.closest('button')?.textContent ?? hit?.tagName;
	})).toBe('target');
	const r = (await target.boundingBox())!;
	await page.mouse.click(r.x + r.width / 2, r.y + r.height / 2);
}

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
		job_key: job.key, kind: job.kind, description: job.key, selection: Object.keys(run.members[i]?.nodes ?? {}), job_concurrency_limits: [],
		concurrency: null, resolved_concurrency: { limit: 4 }, overlap: 'queue', work: { command: 'build', clone_from: null },
		declared_at: { path: `jobs/warehouse/${job.folder}/${job.key}.toml`, line: 1 }
	})) }));
	await page.setViewportSize({ width: 1600, height: 1000 });
	await page.goto(`/runs/${run.id}`);
	await page.getByRole('tab', { name: 'Graph' }).click();
	const members = page.locator('.svelte-flow__node-member');
	const toggle = page.getByRole('button', { name: 'Folders', exact: true });
	await expect(members).toHaveCount(48);
	await toggle.click();
	await expect(page.locator('.svelte-flow__node-jobFolder')).toHaveCount(8);
	const opened = new Set<string>();
	for (const folder of ['orders', 'billing', 'billing/close']) {
		const card = page.locator(`.svelte-flow__node-jobFolder[data-id$="/${folder}"]`);
		await press(card);
		await expect(card).toHaveCount(0);
		await expect(toggle).toHaveAttribute('aria-pressed', 'true');
		opened.add(folder);
		const expected = jobs.filter(j => opened.has(j.folder)).map(j => `member:${j.key}`).sort();
		await expect.poll(() => members.evaluateAll(els => els.map(el => el.getAttribute('data-id')).sort())).toEqual(expected);
	}
	await press(page.locator('[data-id$="/billing"] .folder-head'));
	await expect(page.locator('.svelte-flow__node-jobFolder[data-id$="/billing"]')).toBeVisible();
	await expect(members).toHaveCount(6);
	await expect(members.filter({ hasText: 'orders' })).toHaveCount(6);
	await expect(toggle).toHaveAttribute('aria-pressed', 'true');
	await page.setViewportSize({ width: 1100, height: 850 });
	await page.getByRole('button', { name: 'Fit view' }).click();
	await expect.poll(() => page.locator('.svelte-flow__node').evaluateAll(nodes => {
		const pane = nodes[0].closest('.svelte-flow')!.getBoundingClientRect();
		return nodes.filter(node => {
			const r = node.getBoundingClientRect();
			return r.left < pane.left || r.right > pane.right || r.top < pane.top || r.bottom > pane.bottom;
		}).map(node => node.getAttribute('data-id'));
	})).toEqual([]);
});

// The consumer's group-run spec covers the default (Kind off, reduced motion).
test('a selected job keeps both folder headers clickable with Kind on and motion enabled', async ({ page }) => {
	const jobs = ['load_orders', 'stage_orders', 'orders_mart'].map(key => ({ key, kind: 'job' as const, concurrency: null, limit: 4 }));
	const fake = new FakeControl({ shop: { jobs: [...jobs, { key: 'nightly', kind: 'job_group', concurrency: null, limit: 4 }] } });
	const run = fake.startGroupRun('nightly', 160);
	run.members[0].nodes['model:load_orders_0'] = 'success';
	run.members[0].nodes['model:load_orders_1'] = 'running';
	await fake.install(page);
	await page.addInitScript(() => localStorage.setItem('sqlbuild.lineage.nodeFields', JSON.stringify({ kind: true })));
	await page.emulateMedia({ reducedMotion: 'no-preference' });
	await page.setViewportSize({ width: 1600, height: 1000 });
	await page.goto(`/runs/${run.id}`);
	await page.getByRole('tab', { name: 'Graph' }).click();
	await press(page.locator('[data-id="member:load_orders"]'));
	const folders = page.locator('.svelte-flow__node-folder');
	const heads = page.locator('.svelte-flow__node-folderBox .folder-head');
	await expect(folders.locator('.status span')).toHaveText(['1 running', '1 ok', '158 waiting']);
	await press(folders.first());
	await expect(heads).toHaveCount(1);
	await press(folders.first());
	await expect(heads).toHaveCount(2);
	await expect(page.locator('.svelte-flow__node-asset b[title]').first()).toBeAttached();
	await press(heads.last());
	await expect(heads).toHaveCount(1);
	await press(heads.first());
	await expect(heads).toHaveCount(0);
	await expect(folders).toHaveCount(1);
});

test('a phone can pan to the far end of a job group at the readable fit floor', async ({ page }) => {
	await page.setViewportSize({ width: 390, height: 844 });
	await page.goto('/jobs/warehouse_nightly?mock');
	const graph = page.locator('.graph-canvas:not(.unfitted)');
	await graph.locator('.svelte-flow__node-member').first().waitFor({ timeout: 20_000 });
	await expect.poll(() => scaleOf(page)).toBeCloseTo(0.35);
	const id = await graph.locator('.svelte-flow__node-member').evaluateAll(nodes =>
		nodes.sort((a, b) => b.getBoundingClientRect().right - a.getBoundingClientRect().right)[0].getAttribute('data-id'));
	const last = graph.locator(`[data-id="${id}"]`);
	await expect(last).not.toBeInViewport();
	const pane = (await graph.boundingBox())!;
	for (let i = 0; i < 20; i++) {
		const r = (await last.boundingBox())!;
		const dx = r.x + r.width / 2 - pane.x - pane.width / 2;
		const dy = r.y + r.height / 2 - pane.y - pane.height / 2;
		if (Math.abs(dx) < 5 && Math.abs(dy) < 5) break;
		const x = pane.x + pane.width / 2, y = pane.y + pane.height / 2;
		const steps = Math.max(1, Math.abs(dx) * 3 / pane.width, Math.abs(dy) * 3 / pane.height);
		await page.mouse.move(x, y);
		await page.mouse.down();
		await page.mouse.move(x - dx / steps, y - dy / steps, { steps: 5 });
		await page.mouse.up();
	}
	await expect(last).toBeInViewport({ ratio: 0.99 });
	expect(await scaleOf(page)).toBeCloseTo(0.35);
});
