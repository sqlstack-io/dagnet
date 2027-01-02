import { execFileSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';

// These tests publish and launch jobs on the same live target. Each needs its own change stream interval.
test.describe.configure({ mode: 'default' });
test.use({ extraHTTPHeaders: { 'X-Dagnet-User': 'orders' }, actionTimeout: 10000 });

const visibility = (page: import('@playwright/test').Page, hidden: boolean) => page.evaluate((hidden) => {
	Object.defineProperty(document, 'hidden', { configurable: true, value: hidden });
	document.dispatchEvent(new Event('visibilitychange'));
}, hidden);

test('one and ten tabs share history, reasons, health and lost-run lookups', async ({ browser }) => {
	const target = `${process.env.UI_URL}/api/control/locations/${process.env.LOCATION_ID}/targets/local`;
	const trace = () => readFileSync(process.env.STATEMENTS!, 'utf8').split('\n').slice(0, -1)
		.map(line => JSON.parse(line)).filter(row => row.pid === Number(process.env.SERVER_PID));
	const queries = ['s.generation AS snapshot_generation, s.git_revision', 'SELECT event_type, run_id, payload FROM',
		'invocation_sequence, payload FROM', 'SELECT node_key FROM', 'ended_at IS NOT NULL AND status IN'];
	const tabs: import('@playwright/test').Page[] = [];
	try {
		for (const count of [1, 10]) {
			while (tabs.length < count) tabs.push(await browser.newPage({ extraHTTPHeaders: { 'X-Dagnet-User': 'orders' } }));
			const start = trace().length;
			const results = await Promise.all(tabs.map(async tab => {
				const answers = await Promise.all([`runs?limit=${count === 1 ? 100 : 1000}`, 'health',
					`runs/${process.env.FAILED_RUN}/lost-run-blocks`, 'lost-run-blocks'].map(async path => {
					const response = await tab.request.get(`${target}/${path}`);
					expect(response.status()).toBe(200);
					return response.json();
				}));
				return [answers[0].runs.map((run: { run_id: string }) => run.run_id), answers[1].state, ...answers.slice(2)];
			}));
			expect(results[0][0]).toHaveLength(100);
			expect(results[0][0][0]).toBe(process.env.FAILED_RUN);
			expect(results).toEqual(Array(count).fill(results[0]));
			const reads = trace().slice(start);
			const totals = queries.map(pattern => reads.filter(row => row.sql.includes(pattern)).length);
			console.log({ count, totals });
			if (count === 1) expect(totals).toEqual([1, 1, 1, 1, 1]);
			else {
				expect(totals.slice(0, 2)).toEqual([1, 1]);
				for (const total of totals.slice(2)) expect(total).toBeLessThanOrEqual(2);
			}
		}
	} finally {
		await Promise.all(tabs.map(tab => tab.close()));
	}
});

test('a hidden Runs page pauses polling and catches up once when its stream reopens', async ({ page }) => {
	await page.clock.install();
	const reads: string[] = [];
	page.on('request', (request) => {
		const path = new URL(request.url()).pathname;
		if (path.startsWith('/api/')) reads.push(path);
	});
	const pages = () => reads.filter((path) => path.endsWith('/runs/page'));
	await page.goto('/runs?tab=cancelled');
	await expect(page.getByText('No cancelled runs.')).toBeVisible();
	// First load and the server's initial `all`. Playwright forces focus on every page.
	await expect.poll(() => pages().length).toBeGreaterThanOrEqual(2);
	await visibility(page, true);
	reads.length = 0;
	await page.clock.runFor(65_000);
	expect(reads).toEqual([]);
	await visibility(page, false);
	await expect.poll(() => pages().length).toBe(1);
	await page.clock.runFor(1500);
	expect(pages()).toHaveLength(1);
	expect(reads.filter((path) => path.endsWith('/changes'))).toHaveLength(1);
	expect(reads.filter((path) => path.endsWith('/snapshot-names'))).toHaveLength(1);
	await expect(page.getByText('No cancelled runs.')).toBeVisible();
});

test('the installed server remembers folders and fits the nested jobs', async ({ page }) => {
	await page.goto('/jobs/nightly_job_group');
	const folders = page.getByRole('button', { name: 'Folders', exact: true });
	await folders.click();
	await expect(folders).toHaveAttribute('aria-pressed', 'true');
	await page.evaluate(() => localStorage.clear());
	await page.reload();
	await expect(folders).toHaveAttribute('aria-pressed', 'true');
	await page.getByTitle('Close every job').click();
	// Fit the collapsed graph explicitly, just as when the first fit lands after collapse.
	// Otherwise the initial expanded layout can leave enough zoomed-out space to hide clipping.
	await expect(page.locator('.svelte-flow__node-jobFolder[data-id$="/billing"]')).toBeInViewport();
	await page.getByRole('button', { name: 'Fit view' }).click();
	await expect(page.locator('.svelte-flow__viewport')).toHaveCSS('transform', /^matrix\(1, 0, 0, 1, /);
	for (const name of ['billing', 'close']) {
		const card = page.locator(`.svelte-flow__node-jobFolder[data-id$="/${name}"]`);
		await card.click();
		await expect(card).toHaveCount(0);
	}
	for (const job of ['items_job', 'payments_job', 'returns_job', 'orders_only_job']) {
		await expect(page.locator(`.svelte-flow__node-member[data-id="member:${job}"]`)).toBeInViewport({ ratio: 0.99 });
	}
});

test('filtering the runs list reads one page with its counts', async ({ page }) => {
	await page.goto('/runs?tab=cancelled');
	await expect(page.getByText('No cancelled runs.')).toBeVisible();
	const reads: URL[] = [];
	page.on('request', (request) => {
		const url = new URL(request.url());
		// The initial live resync can still be reading the previous tab.
		if (url.pathname.endsWith('/runs/page') && JSON.parse(url.searchParams.get('query')!).tab === 'cancelled') return;
		if (/\/targets\/local\/runs(\/page)?$/.test(url.pathname)) reads.push(url);
	});
	await page.getByRole('tab', { name: 'Failed' }).click();
	await expect(page.locator(`a[title="${process.env.FAILED_RUN}"]`)).toBeVisible();
	expect(reads).toHaveLength(1);
	expect(reads[0].pathname).toMatch(/\/runs\/page$/);
	expect(JSON.parse(reads[0].searchParams.get('query')!)).toMatchObject({ tab: 'failed', limit: 50 });
});

test('the failed node has an expandable cause and a working log filter', async ({ page }) => {
	await page.goto(`/runs/${process.env.FAILED_RUN}`);
	const log = page.locator('.log');
	const row = log.locator('tr.error').filter({ hasText: 'invoices' }).first();
	await expect(log).toContainText('run started');
	await expect(row).toContainText('From Output: Missing order number');
	await row.locator('td.opens').click();
	await expect(log.locator('tr.detail')).toContainText('Missing order number');
	await row.getByRole('link', { name: 'invoices', exact: true }).click();
	await expect(page.getByLabel('Filter the log')).toHaveValue(/node:invoices/);
	await expect(log).not.toContainText('run started');
	await expect(row).toBeVisible();
});

test('publication pages keep named and serving versions separate across a publish', async ({ page }) => {
	const feed = Promise.withResolvers<void>();
	await page.route('**/changes', async (route) => {
		await feed.promise;
		await route.continue();
	});
	await page.goto('/artifact-store');
	const group = (name: string) => page.locator('details').filter({ has: page.getByText(name, { exact: true }) });
	const versions = (name: string) => group(name).locator('tbody td:first-child');
	await group('review').locator('summary').click();
	for (const name of ['default', 'review']) {
		const latest = name === 'default' ? /v4\s*Serving/ : /^v4$/;
		await expect(versions(name)).toHaveText([latest, 'v3', 'v2']);
		await group(name).getByRole('button', { name: 'Show 1 older' }).click();
		await expect(versions(name)).toHaveText([latest, 'v3', 'v2', 'v1']);
	}
	const resync = page.waitForResponse((response) => response.url().endsWith('/publication-groups'));
	feed.resolve();
	await (await resync).finished();
	await page.evaluate(() => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done()))));
	await expect(versions('default')).toHaveCount(4);
	await expect(versions('review').last()).toBeVisible();
	await expect(versions('review')).toHaveCount(4);
	const [dgn, ...args] = JSON.parse(process.env.PUBLISH!);
	execFileSync(dgn, args, { cwd: process.env.PROJECT, env: { PATH: process.env.PATH, HOME: process.env.DGN_HOME, ORDER_COUNT: '17' }, timeout: 60000 });
	await expect(group('review').locator('summary')).toContainText('5 versions', { timeout: 30000 });
	await expect(versions('review')).toHaveText(['v5', 'v4', 'v3']);
	await expect(versions('default')).toHaveText([/v4\s*Serving/, 'v3', 'v2', 'v1']);
	await page.reload();
	await group('review').locator('summary').click();
	await group('review').getByRole('button', { name: 'Show 2 older' }).click();
	await expect(versions('review')).toHaveText(['v5', 'v4', 'v3', 'v2', 'v1']);
	await expect(versions('default')).toHaveText([/v4\s*Serving/, 'v3', 'v2']);
});

async function injectFaults(page: import('@playwright/test').Page, list: 'runs' | 'checks') {
	await page.clock.install();
	await page.addInitScript((list) => {
		const listen = EventSource.prototype.addEventListener;
		EventSource.prototype.addEventListener = function (type: string, handler: EventListener, options?: AddEventListenerOptions) {
			let late: Event | undefined;
			let running: string | undefined;
			listen.call(this, type, (event: Event) => {
				const mode = document.documentElement.dataset.fault;
				const data = mode && type === 'changed' && JSON.parse((event as MessageEvent).data);
				if (mode === 'overlap' && data?.delta) {
					const status = data.delta.runs[0]?.status;
					if (status === 'running') running = (event as MessageEvent).data;
					if (status === 'success' && running) {
						// Trigger a fresh read at completion and deliver a real earlier row before it resolves.
						const lastEventId = (event as MessageEvent).lastEventId;
						this.close();
						handler.call(this, new MessageEvent('changed', { lastEventId, data: '{"topic":"all"}' }));
						handler.call(this, new MessageEvent('changed', { lastEventId: `1:${Number(lastEventId.split(':')[1]) + 1}`, data: running }));
						document.documentElement.dataset.fault = 'replayed';
						return;
					}
					handler.call(this, event);
					return;
				}
				if (list === 'runs' ? data?.delta : data?.checks?.some((row: { node_key: string }) => row.node_key === 'check:counted')) {
					delete document.documentElement.dataset.fault;
					if (mode === 'late') late = event;
					return;
				}
				handler.call(this, event);
				if (late) handler.call(this, late);
				late = undefined;
			}, options);
		};
	}, list);
}

for (const path of ['/runs', '/runs?q=job:orders_job']) test(`${path} matches the server after changes and missing or late rows`, async ({ page }) => {
	test.setTimeout(100_000);
	await injectFaults(page, 'runs');
	const reads: string[] = [];
	page.on('request', request => { if (new URL(request.url()).pathname.endsWith('/runs/page')) reads.push(request.url()); });
	await page.goto(path);
	await expect.poll(() => reads.length).toBeGreaterThanOrEqual(2);
	const url = new URL(reads[0]);
	const location_id = url.pathname.split('/locations/')[1].split('/')[0];
	for (const fault of ['', 'drop', 'late', 'disconnect', 'overlap']) {
		reads.length = 0;
		if (fault === 'disconnect') {
			await visibility(page, true);
			await page.clock.runFor(65_000);
		} else await page.evaluate(value => { document.documentElement.dataset.fault = value; }, fault);
		const run_id = randomUUID();
		const response = await page.request.post(`${url.origin}/api/control/runs`, {
			headers: { Origin: url.origin },
			data: { run_id, location_id, target: 'local', job_key: 'orders_job', select: ['asset:orders'], exclude: ['check:counted'], reason: 'Build orders', priority: 0 }
		});
		expect(await response.json()).toMatchObject({ applied: true });
		const latest = async () => (await (await page.request.get(url.href)).json()).runs as { run_id: string; status: string }[];
		await expect.poll(async () => (await latest()).find(row => row.run_id === run_id)?.status, { timeout: 20_000 }).toBe('success');
		if (fault === 'disconnect') await visibility(page, false);
		if (fault === 'overlap') await expect(page.locator('html')).toHaveAttribute('data-fault', 'replayed');
		await expect(page.locator('tr').filter({ has: page.getByTitle(run_id, { exact: true }) }).getByTestId('run-status')).toHaveText('Succeeded', { timeout: 20_000 });
		const ids = await page.locator('.run-id a').evaluateAll(links => links.map(link => link.getAttribute('title')));
		expect(ids).toEqual((await latest()).slice(0, ids.length).map(row => row.run_id));
		expect(reads).toHaveLength(fault ? 1 : 0);
	}
});

test('a refreshed second page stays loaded through later run changes', async ({ page }) => {
	const initial = page.waitForResponse(response => response.url().includes('/runs/page?'));
	await page.goto('/runs');
	const url = new URL((await initial).url());
	const location_id = url.pathname.split('/locations/')[1].split('/')[0];
	await expect(page.locator('.run-id a').first()).toBeVisible();
	const viewport = page.locator('.sb-table-scroll:has(table.runs)');
	const height = () => viewport.evaluate(el => el.scrollHeight);
	const firstHeight = await height();
	expect(firstHeight).toBeGreaterThan(0);
	const second = page.waitForResponse(response => response.url().includes('/runs/page?') && !!JSON.parse(new URL(response.url()).searchParams.get('query')!).cursor);
	const subscribed = page.waitForResponse(response => response.url().includes('/runs/page?') && JSON.parse(new URL(response.url()).searchParams.get('query')!).limit === 100);
	await viewport.evaluate(el => { el.scrollTop = el.scrollHeight; });
	expect((await (await second).json()).runs).toHaveLength(50);
	expect((await (await subscribed).json()).runs).toHaveLength(100);
	await expect.poll(height).toBeGreaterThan(firstHeight * 1.8);
	await viewport.evaluate(el => { el.scrollTop = 0; });
	const loadedHeight = await height();
	const reads: string[] = [];
	page.on('request', request => { if (new URL(request.url()).pathname.endsWith('/runs/page')) reads.push(request.url()); });
	const run_id = randomUUID();
	const response = await page.request.post(`${url.origin}/api/control/runs`, {
		headers: { Origin: url.origin },
		data: { run_id, location_id, target: 'local', job_key: 'orders_job', select: ['asset:orders'], exclude: ['check:counted'], reason: 'Build orders', priority: 0 }
	});
	expect(await response.json()).toMatchObject({ applied: true });
	await expect(page.locator('tr').filter({ has: page.getByTitle(run_id, { exact: true }) }).getByTestId('run-status')).toHaveText('Succeeded', { timeout: 20_000 });
	expect(await height()).toBe(loadedHeight);
	expect(reads).toEqual([]);
});

test('expanded job runs finish live without rereading the group', async ({ page }) => {
	const reads: URL[] = [];
	page.on('request', request => {
		const url = new URL(request.url());
		if (url.pathname.endsWith('/runs/page')) reads.push(url);
	});
	await page.goto('/runs?range=24h');
	await expect.poll(() => reads.length).toBeGreaterThanOrEqual(2);
	const location_id = reads[0].pathname.split('/locations/')[1].split('/')[0];
	const run_id = randomUUID();
	const response = await page.request.post(`${reads[0].origin}/api/control/runs`, {
		headers: { Origin: reads[0].origin },
		data: { run_id, location_id, target: 'local', job_key: 'nightly_job_group', priority: 0, exclude: [], reason: 'Build nightly' }
	});
	expect(await response.json()).toMatchObject({ applied: true });
	const group = page.locator('tr').filter({ has: page.getByTitle(run_id, { exact: true }) });
	// Hold the parent snapshot across a real live update while the children load normally.
	await page.evaluate(() => {
		const changed = Promise.withResolvers<void>();
		const listen = EventSource.prototype.addEventListener;
		EventSource.prototype.addEventListener = function (type, handler, options) {
			if (type === 'changed') listen.call(this, type, (event) => {
				if (JSON.parse((event as MessageEvent).data).delta) changed.resolve();
			});
			listen.call(this, type, handler, options);
		};
		const fetch = window.fetch;
		window.fetch = async (...args) => {
			const response = await fetch(...args);
			const url = new URL(response.url);
			if (url.pathname.endsWith('/runs/page') && !JSON.parse(url.searchParams.get('query')!).parentRunId) await changed.promise;
			return response;
		};
	});
	reads.length = 0;
	await group.getByTitle(/Show the .* job runs in this group/).click();
	const statuses = page.locator('tr.child').getByTestId('run-status');
	await expect(statuses.first()).toBeVisible();
	expect(await statuses.allTextContents()).not.toEqual(Array(4).fill('Succeeded'));
	expect(reads).toHaveLength(2);
	reads.length = 0;
	await expect(statuses).toHaveText(Array(4).fill('Succeeded'), { timeout: 20_000 });
	await expect(group.getByTestId('run-status')).toHaveText('Succeeded');
	expect(reads).toEqual([]);
});

test('the Checks list follows real results and recovers a lost or late update', async ({ page }) => {
	test.setTimeout(100_000);
	await injectFaults(page, 'checks');
	const reads: string[] = [];
	page.on('request', request => { if (request.url().endsWith('/checks') && request.resourceType() === 'fetch') reads.push(request.url()); });
	await page.goto('/checks');
	await expect(page.getByTitle('counted', { exact: true })).toBeVisible();
	await expect.poll(() => reads.length).toBeGreaterThanOrEqual(2);
	const url = new URL(reads[0]);
	const location_id = url.pathname.split('/locations/')[1].split('/')[0];
	for (const fault of ['', 'drop', 'late', 'disconnect']) {
		reads.length = 0;
		if (fault === 'disconnect') {
			await visibility(page, true);
			await page.clock.runFor(65_000);
		} else await page.evaluate(value => { document.documentElement.dataset.fault = value; }, fault);
		const run_id = randomUUID();
		const response = await page.request.post(`${url.origin}/api/control/runs`, {
			headers: { Origin: url.origin },
			data: { run_id, location_id, target: 'local', job_key: 'orders_job', select: ['asset:orders', 'check:counted'], exclude: [], reason: 'Check orders', priority: 0 }
		});
		expect(await response.json()).toMatchObject({ applied: true });
		const latest = async () => (await (await page.request.get(url.href)).json()).find((row: { node_key: string }) => row.node_key === 'check:counted');
		await expect.poll(async () => (await latest())?.run_id, { timeout: 20_000 }).toBe(run_id);
		const result = await latest();
		expect(result.status).toBe('success');
		if (fault === 'disconnect') {
			const reopened = page.waitForRequest('**/changes');
			await visibility(page, false);
			await reopened;
		}
		await expect(page.locator('tr').filter({ hasText: 'counted' }).locator('.mini-strip i')).toHaveCount(result.recent_outcomes.length, { timeout: 20_000 });
		expect(reads).toHaveLength(fault ? 1 : 0);
	}
});

test('one and ten live Checks tabs share the incremental read and match the listing', async ({ browser, request }) => {
	test.setTimeout(120_000);
	const statements = () => readFileSync(process.env.STATEMENTS!, 'utf8').split('\n').slice(0, -1)
		.map(line => JSON.parse(line)).filter(row => row.pid === Number(process.env.SERVER_PID));
	const tabs: import('@playwright/test').Page[] = [];
	const listingRequests: string[] = [];
	const totals = new Map([[1, { reads: 0, work: 0 }], [10, { reads: 0, work: 0 }]]);
	try {
		for (const count of [1, 1, 10, 10]) {
			while (tabs.length < count) {
				// Independent browser contexts avoid the HTTP/1 connection limit on EventSource.
				const tab = await browser.newPage({ extraHTTPHeaders: { 'X-Dagnet-User': 'orders' } });
				tabs.push(tab);
				await tab.addInitScript(() => {
					const listen = EventSource.prototype.addEventListener;
					EventSource.prototype.addEventListener = function (type, handler, options) {
						if (type === 'changed') listen.call(this, type, (event: Event) => {
							for (const row of JSON.parse((event as MessageEvent).data).checks ?? []) {
								if (row.node_key === 'check:counted') document.documentElement.dataset.result = JSON.stringify(row);
							}
						}, options);
						listen.call(this, type, handler, options);
					};
				});
				let listings = 0;
				tab.on('response', response => {
					if (response.url().endsWith('/checks') && response.request().resourceType() === 'fetch') listings++;
				});
				await tab.goto(`${process.env.UI_URL}/checks`);
				await expect.poll(() => listings).toBeGreaterThanOrEqual(2);
				await expect(tab.getByTitle('counted', { exact: true })).toBeVisible();
				tab.on('request', req => {
					if (req.url().endsWith('/checks') && req.resourceType() === 'fetch') listingRequests.push(req.url());
				});
			}
			const path = await tabs[0].evaluate(() => performance.getEntriesByType('resource').find(e => e.name.endsWith('/checks'))!.name);
			const location_id = path.split('/locations/')[1].split('/')[0];
			const start = statements().length;
			const run_id = randomUUID();
			const response = await request.post(`${process.env.UI_URL}/api/control/runs`, {
				headers: { Origin: process.env.UI_URL! },
				data: { run_id, location_id, target: 'local', job_key: 'orders_job', select: ['asset:orders', 'check:counted'], exclude: [], reason: 'Check orders', priority: 0 }
			});
			expect(await response.json()).toMatchObject({ applied: true });
			const results = await Promise.all(tabs.map(async tab => {
				await tab.waitForFunction(id => JSON.parse(document.documentElement.dataset.result ?? 'null')?.run_id === id, run_id);
				const result = await tab.evaluate(() => JSON.parse(document.documentElement.dataset.result!));
				await expect(tab.locator('tr').filter({ hasText: 'counted' }).locator('.mini-strip i')).toHaveCount(result.recent_outcomes.length);
				return result;
			}));
			expect(listingRequests).toEqual([]);
			const reads = statements().slice(start).filter(row => row.sql.includes('n.finished_storage_id AS storage_id'));
			expect(reads.length).toBeGreaterThan(0);
			expect(reads.filter(row => row.sql.includes("n.kind='check'"))).toEqual([]);
			const latest = (await (await request.get(path)).json()).find((r: { node_key: string }) => r.node_key === 'check:counted');
			expect(results).toEqual(Array(count).fill(latest));
			const total = totals.get(count)!;
			total.reads += reads.length;
			total.work += reads.reduce((sum, r) => sum + (r.steps ?? r.rows), 0);
		}
		console.log(Object.fromEntries(totals));
		for (const metric of ['reads', 'work'] as const) {
			expect(totals.get(1)![metric]).toBeGreaterThan(0);
			expect(totals.get(10)![metric]).toBeLessThanOrEqual(1.5 * totals.get(1)![metric]);
		}
	} finally {
		await Promise.all(tabs.map(tab => tab.close()));
	}
});
