import { expect, test } from '@playwright/test';
import { scaleOf, zoomTo } from './zoom';

for (const [width, stage] of [[1280, 'name'], [390, 'pill']] as const) {
	for (const theme of ['light', 'dark']) {
		test(`Compact Lineage names and counts fit at ${width}px in ${theme}`, async ({ page }) => {
			await page.setViewportSize({ width, height: 1000 });
			await page.goto('/lineage?mock&awkward');
			const graph = page.locator('.graph-canvas:not(.unfitted)');
			await expect(graph).toHaveAttribute('data-stage', stage);
			await page.evaluate(async dark => {
				document.documentElement.classList.toggle('dark', dark);
				await document.fonts.ready;
			}, theme === 'dark');
			const zoom = await scaleOf(page);
			const text = await graph.locator('.box .head .name, .box .head .faint, .node .head .name, .pill .nm, .pill .cbadge').evaluateAll((labels, scale) =>
				labels.filter(el => el.checkVisibility({ visibilityProperty: true })).map(el => ({
					label: el.textContent, badge: el.matches('.cbadge'), heading: el.matches('.box .head .name'),
					px: parseFloat(getComputedStyle(el).fontSize) * scale,
					clipped: el.scrollWidth > el.clientWidth + 1 && !(el.matches('.folder-head .name') && el.clientWidth > 0 && el.hasAttribute('title') && getComputedStyle(el).textOverflow === 'ellipsis')
				})), zoom);
			expect(text.some(t => t.heading)).toBe(true);
			expect(text.some(t => t.badge)).toBe(true);
			expect(text.filter(t => Number(t.px.toFixed(3)) < 10 || t.clipped)).toEqual([]);
			const heading = graph.locator('.folder-head').first();
			const totals = heading.locator('.faint');
			await expect(totals).toContainText('342 stale');
			await expect(totals).toContainText('57 failed');
			const right = await totals.evaluate(el => el.getBoundingClientRect().right);
			expect(right).toBeLessThanOrEqual(await heading.evaluate(el => Math.min(
				el.getBoundingClientRect().right, el.closest('.graph-canvas')!.getBoundingClientRect().right, innerWidth
			)));
			const bottom = await heading.evaluate(el => el.getBoundingClientRect().bottom);
			const gaps = await graph.locator('.pill:not([data-parent=""]) .cbadge:visible').evaluateAll((badges, header) => badges.map(b => {
				const name = b.parentElement!.querySelector('.nm')!.getBoundingClientRect();
				const badge = b.getBoundingClientRect();
				return Math.min(badge.top - header, name.top - badge.bottom);
			}), bottom);
			expect(gaps.length).toBeGreaterThan(0);
			expect(Math.min(...gaps)).toBeGreaterThan(0);
			// Force the name to give way inside the box without changing the viewport or fit.
			await heading.evaluate(el => (el as HTMLElement).style.width = '75%');
			expect(await heading.evaluate(el => {
				const name = el.querySelector('.name')!;
				const counts = el.querySelector('.faint')!;
				return name.hasAttribute('title') && getComputedStyle(name).textOverflow === 'ellipsis' && name.getBoundingClientRect().right <= counts.getBoundingClientRect().left && counts.getBoundingClientRect().right <= el.getBoundingClientRect().right;
			})).toBe(true);
		});
	}
}

test('Compact Lineage keeps totals inside a narrower canvas without a pan', async ({ page }) => {
	await page.setViewportSize({ width: 430, height: 1000 });
	await page.goto('/lineage?mock&awkward');
	const totals = page.locator('.graph-canvas:not(.unfitted) .folder-head .faint').first();
	await expect(totals).toContainText('57 failed');
	await page.evaluate(() => document.fonts.ready);
	const right = () => totals.evaluate(el => el.getBoundingClientRect().right);
	await expect.poll(right).toBeLessThanOrEqual(430);
	await page.setViewportSize({ width: 390, height: 1000 });
	await expect.poll(right).toBeLessThanOrEqual(390);
});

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
