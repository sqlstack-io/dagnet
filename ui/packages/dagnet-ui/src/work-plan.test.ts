import { render } from 'svelte/server';
import { expect, it } from 'vitest';
import WorkPlanView from './work-plan.svelte';
import type { WorkPlan } from './clone-groups';

const preview = (work: WorkPlan, missing: string | null = null) => render(WorkPlanView, {
	props: {
		command: work.command, work, missing, failed: false, planning: false, onreplan: () => {},
		folderOfNode: () => 'sales', nodeHref: (key) => `/nodes/${key}`,
		plannedActionLabel: { dropped: 'drop', recreate_view: 'recreate view' }
	}
}).body;

it('groups a clone by destination and host folder and links to the host catalog', () => {
	const html = preview({ command: 'clone', from: 'source', to: 'target', nodes: [
		{ node: 'model:orders', action: 'recreate_view', origin: 'raw.orders', destination: 'reports.orders' }
	] });
	expect(html).toContain('data-key="s:reports/f:sales"');
	expect(html).toContain('href="/nodes/model:orders"');
	expect(html).toContain('1 recreate view');
});

it('keeps janitor reasons and blocked schemas behind the preview permission', () => {
	const work: WorkPlan = {
		command: 'janitor', nodes: [], blockedSchemas: ['incoming'],
		kept: [{ name: 'orders', reason: 'Still in use' }]
	};
	const html = preview(work);
	expect(html).toContain('incoming');
	expect(html).toContain('orders');
	expect(html).toContain('Still in use');
	const denied = preview(work, 'run.janitor');
	expect(denied).toContain('run.janitor');
	expect(denied).not.toMatch(/incoming|orders|Still in use|Plan again/);
});
