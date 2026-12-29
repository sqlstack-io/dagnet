import { expect, test } from '@playwright/test';
import { scaleOf, zoomTo } from './zoom';

// Run in the pinned consumer's layout project. The open folder uses the job box component.
for (const [width, stage] of [[1916, 'name'], [1920, 'full']] as const) {
	test(`Lineage at ${width}px keeps box headings readable in the ${stage} stage`, async ({ page }) => {
		await page.setViewportSize({ width, height: 1000 });
		await page.goto('/lineage?mock&awkward');
		const graph = page.locator('.graph-canvas:not(.unfitted)');
		await expect(graph.locator('.box .head .name').first()).toBeVisible();
		await expect(graph).toHaveAttribute('data-stage', stage);
		const zoom = await scaleOf(page);
		const sizes = await graph.locator('.box .head .name').evaluateAll(names => names.map(name => parseFloat(getComputedStyle(name).fontSize)));
		expect(Math.min(...sizes) * zoom).toBeGreaterThanOrEqual(10);
	});
}

for (const path of ['/lineage?mock&awkward', '/jobs/warehouse_nightly?mock&awkward', '/lineage?mock', '/jobs/forecast_v2_eu_job?mock']) {
	test(`Full cards and box text stay readable at the lowest full zoom: ${path}`, async ({ page }) => {
		await page.goto(path);
		const graph = page.locator('.graph-canvas:not(.unfitted)').first();
		await graph.locator('.svelte-flow__node').first().waitFor();
		// zoomTo has a ±0.02 tolerance. Sample full cards and project their CSS sizes to the 0.80 boundary.
		await zoomTo(page, 0.82);
		await expect(graph).toHaveAttribute('data-stage', 'full');
		// Include direct text (counts, times, drift, links and status), not just the first title.
		const sizes = await graph.locator('.svelte-flow__node *').evaluateAll(elements => elements.flatMap(el => {
			if (!el.checkVisibility({ visibilityProperty: true }) || !Array.from(el.childNodes).some(n => n.nodeType === Node.TEXT_NODE && n.textContent?.trim())) return [];
			return [{ text: el.textContent, px: parseFloat(getComputedStyle(el).fontSize) * 0.8 }];
		}));
		expect(sizes.length).toBeGreaterThan(0);
		expect(sizes.filter(s => s.px < 10)).toEqual([]);
	});
}
