import { expect, test } from '@playwright/test';

test('Events keeps failure text, tags and node links in view when the log narrows', async ({ page }) => {
	await page.goto('/runs/run-4f2a?mock');
	const log = page.locator('.log');
	const row = log.locator('tr.error').filter({ hasText: 'E2103' });
	const failure = row.locator('.said');
	for (const width of [1280, 390]) {
		await page.setViewportSize({ width, height: 920 });
		await expect(log.getByRole('columnheader', { name: width === 390 ? 'Events' : 'Event', exact: true })).toBeVisible();
		await expect(row.locator('.tag')).toHaveText('failed');
		await expect(failure).toContainText('dim_customers.sql');
		await expect.poll(() => log.locator('.what, .tag, .node-link').evaluateAll((items) => items.every((item) => {
			const rect = item.getBoundingClientRect();
			return rect.left >= 0 && rect.right <= innerWidth;
		}))).toBe(true);
	}
	await expect.poll(() => failure.evaluate((el) => el.scrollWidth - el.clientWidth)).toBe(0);
	const node = row.getByRole('link', { name: 'dim_customers', exact: true });
	// Keep the link below the sticky filters in the short phone pane.
	const split = page.getByRole('separator', { name: /Resize the timeline/ });
	for (let i = 0; i < 6; i++) await split.press('ArrowUp');
	await row.evaluate((el) => el.scrollIntoView({ block: 'end' }));
	await node.click();
	await expect(page.getByLabel('Filter the log')).toHaveValue(/node:dim_customers/);
	await expect(log.locator('tr.detail')).toHaveCount(0);
});
