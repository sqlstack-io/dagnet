import { expect, test } from '@playwright/test';

test.use({ viewport: { width: 390, height: 720 } });

for (const path of ['catalog', 'checks', 'runs', 'jobs', 'triggers']) {
	test(`${path} keeps the row and its status in the phone viewport`, async ({ page }) => {
		await page.goto(`/${path}?mock&awkward`);
		const list = page.locator('.sb-table-scroll').first();
		const row = list.locator('tbody tr:not(.spacer, .load-row)').first();
		await expect(row).toBeVisible();
		await expect(row.locator('[data-phone="status"]')).toBeVisible();
		expect(await list.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
		expect(await row.evaluate(el => el.scrollHeight <= el.clientHeight + 1)).toBe(true);
		if (path === 'runs') {
			const tabs = page.locator('.page-tabs').first();
			await tabs.locator('button').last().evaluate(el => { el.textContent = 'Cancelled requests'; });
			expect(await tabs.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
			await row.getByRole('checkbox').check();
			const clear = page.getByRole('button', { name: 'Clear selection' });
			await expect(clear).toBeInViewport({ ratio: 1 });
			await clear.click();
			await expect(row.getByRole('checkbox')).not.toBeChecked();
		}
	});
}

test('Plan wraps a long command without inserting shell line breaks', async ({ page }) => {
	await page.goto('/plan?mock');
	const command = page.locator('.line textarea');
	const text = 'sqb build --select orders_and_customers_with_long_model_names customer_activity_by_month';
	await command.fill(text);
	await expect(command).toHaveValue(text);
	expect(await command.evaluate(el => el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight + 1)).toBe(true);
});

test('Lineage fits above a remembered Details sheet', async ({ page }) => {
	await page.addInitScript(() => localStorage.setItem('sb-details:lineage', 'open'));
	await page.goto('/lineage?mock');
	const sheet = page.locator('.inspector-panel');
	await expect(sheet).toBeVisible();
	const graph = page.locator('.graph-canvas:not(.unfitted)').first();
	await expect(graph.locator('.svelte-flow__node').first()).toBeVisible();
	expect((await graph.boundingBox())!.y + (await graph.boundingBox())!.height).toBeLessThanOrEqual((await sheet.boundingBox())!.y + 1);
});
