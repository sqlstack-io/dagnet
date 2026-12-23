<script lang="ts">
	import './layout.css';
	import { onMount } from 'svelte';
	import { afterNavigate, beforeNavigate } from '$app/navigation';
	import { page, updated } from '$app/state';
	import AppNav from '@sqlstack/dagnet-ui/shell/app-nav.svelte';
	import { navDrawer } from '@sqlstack/dagnet-ui/shell/nav-drawer.svelte';
	import Sidebar from '@sqlstack/dagnet-ui/sidebar.svelte';
	import logoForDark from '$brand/dagnet-logo-dark.png';
	import logoForLight from '$brand/dagnet-logo-light.png';
	import { appPath, health, healthReads, PRODUCT, to } from '$lib/app';

	let { children } = $props();

	const path = $derived(appPath(page.url.pathname));

	onMount(() => health.start(healthReads));
	afterNavigate(() => (navDrawer.open = false));

	// After a new build is published, this tab's code points at files that build replaced, so the
	// next page opens with a full load rather than drawing unstyled first.
	beforeNavigate(({ willUnload, from, to: next }) => {
		if (!updated.current || willUnload || !next?.url || next.route.id === from?.route.id) return;
		location.href = next.url.href;
	});
</script>

{#if path === '/login'}
	{@render children()}
{:else}
	<div class="flex h-screen overflow-hidden">
		<AppNav>
			{#snippet sidebar()}
				<Sidebar groups={[]} {path} {to} counts={null} blocked={false} problemsTone="var(--sb-warning)" showGeneral={false} showStatus>
					{#snippet header()}
						<div class="flex items-center gap-2 px-2 pb-4">
							<img src={logoForLight} alt={PRODUCT} class="h-6 w-auto dark:hidden" />
							<img src={logoForDark} alt={PRODUCT} class="hidden h-6 w-auto dark:block" />
						</div>
					{/snippet}
					{#snippet account()}{/snippet}
				</Sidebar>
			{/snippet}
		</AppNav>
		<div class="flex min-w-0 flex-1 flex-col">
			{@render children()}
		</div>
	</div>
{/if}
