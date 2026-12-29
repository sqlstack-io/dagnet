import { expect, test } from '@playwright/test';

test('Status keeps details and last success in view on phones and beside the sidebar', async ({ page }) => {
	await page.goto('/status?mock');
	const row = page.locator('tr[data-component="control_database"]');
	const detail = row.getByTestId('health-detail');
	await expect(detail).toContainText('Host');
	for (const width of [390, 768, 1280]) {
		await page.setViewportSize({ width, height: 900 });
		await row.scrollIntoViewIfNeeded();
		await expect(detail).toBeInViewport({ ratio: 1 });
		await expect(row.locator('td').last()).toBeInViewport({ ratio: 1 });
	}
});
