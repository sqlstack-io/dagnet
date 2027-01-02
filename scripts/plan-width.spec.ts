import { expect, test } from '@playwright/test';

test('Plan fills the command width and stacks reasons on smaller screens', async ({ page }) => {
	await page.setViewportSize({ width: 2000, height: 900 });
	await page.goto(`/plan?mock&large&cmd=${encodeURIComponent('sqb build --changed')}`);
	const row = page.locator('.plan-row').filter({ has: page.locator('.detail:not(:empty)') }).first();
	await expect(row).toBeVisible({ timeout: 30_000 });
	const edge = await page.locator('.cmd').evaluate(el => el.getBoundingClientRect().right - parseFloat(getComputedStyle(el).paddingRight));
	for (const item of [page.locator('.plan-main .summary'), row]) {
		expect(Math.abs(await item.evaluate(el => el.getBoundingClientRect().right) - edge)).toBeLessThan(2);
	}
	await page.setViewportSize({ width: 900, height: 900 });
	const name = await row.locator('.name').evaluate(el => el.getBoundingClientRect().bottom);
	expect(await row.locator('.detail').evaluate(el => el.getBoundingClientRect().top)).toBeGreaterThanOrEqual(name);
});
