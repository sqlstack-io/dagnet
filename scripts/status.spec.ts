import { expect, test } from '@playwright/test';

test('Status keeps details and last success in view on phones and beside the sidebar', async ({ page }) => {
	await page.goto('/status?mock');
	const row = page.locator('tr[data-component="control_database"]');
	const server = page.locator('tr[data-component="server"]');
	const reason = server.locator('td').nth(3);
	await expect(reason).toHaveText('—');
	const detail = row.getByTestId('health-detail');
	await expect(detail).toContainText('Host');
	await expect(row.locator('td').nth(3)).not.toContainText('—');
	// The mock started two days ago. Exercise a long uptime in the same dated cell.
	const since = row.locator('td').nth(2);
	await since.locator('.age').evaluate((age) => { age.textContent = '101d ago'; });
	for (const width of [390, 768, 1280]) {
		await page.setViewportSize({ width, height: 900 });
		await expect(since).toContainText('101d ago');
		expect(await since.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
		if (width === 1280) {
			await expect(reason).toBeVisible();
			expect(await server.evaluate((el) => el.clientHeight)).toBeLessThanOrEqual(48);
		} else {
			await expect(reason).toBeHidden();
		}
		await row.scrollIntoViewIfNeeded();
		await expect(detail).toBeInViewport({ ratio: 1 });
		await expect(row.locator('td').last()).toBeInViewport({ ratio: 1 });
	}
});
