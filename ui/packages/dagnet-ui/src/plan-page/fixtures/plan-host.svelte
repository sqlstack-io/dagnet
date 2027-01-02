<script lang="ts">
	import type { ComponentProps } from 'svelte';
	import PlanView from '../plan-view.svelte';
	import PlanBrowser from '../../plan-browser.svelte';
	import type { BrowsedPlan, PlanBrowserHost } from '../../plan-browser';
	import type { PlanEntry } from '../../plan';
	import { planIndex } from '../../plan-index';

	let { page, blocked }: { page: Omit<ComponentProps<typeof PlanView>, 'browser'>; blocked?: 'one' | 'all' } = $props();
	const index = planIndex<'build', 'build', BrowsedPlan<'build'>>({
		groups: [['build', 'Build']],
		sections: [{ section: 'build', group: 'build', counts: 'run' }],
		parts: [{ key: 'build', group: 'build', label: 'Build', sections: ['build'] }],
		planSections: () => !page.core.picked.length ? [] : [{ section: 'build', title: 'Build', changed: false,
			entries: ['orders', 'reports/fulfillment.orders_by_shipping_region_and_delivery_month_for_north'].map((name) => ({ name, value: 'table', detail: [] })) }]
	});
	const host: PlanBrowserHost<'build', 'build', BrowsedPlan<'build'>, PlanEntry, never, never> = {
		binary: 'dgn', index, to: (path) => path, rowLink: () => null, withoutRows: (p) => p, mergePage: (p) => p
	};
	const plan = $derived<BrowsedPlan<'build'>>({
		changed: null, warnings: [], cant_run: blocked ? [{
			reason: 'missing_secret', provider: 'orders', path: 'orders.py', variables: ['ORDERS_TOKEN'],
			nodes: ['model:orders'], readers: [], sinks: blocked === 'all' ? ['log'] : [], env_file: null
		}] : []
	});
</script>

<PlanView {...page}>
	{#snippet browser()}
		<PlanBrowser {plan} {host} onselect={() => {}} />
	{/snippet}
</PlanView>
