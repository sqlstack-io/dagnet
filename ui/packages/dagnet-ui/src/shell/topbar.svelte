<script lang="ts">
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import MenuIcon from '@lucide/svelte/icons/menu';
	import MoonIcon from '@lucide/svelte/icons/moon';
	import SunIcon from '@lucide/svelte/icons/sun';
	import type { Snippet } from 'svelte';
	import { navDrawer } from './nav-drawer.svelte';
	import { pageTitle } from './page-title';
	import { theme, toggleTheme } from './theme.svelte';

	/**
	 * The bar over every page: its title, where the person is looking, how the server stands, the page's own
	 * actions and the theme. `subject` names what a detail page shows in the browser tab. `where` and `indicator`
	 * are left out by an app that has neither to show, such as a page drawn without a session.
	 */
	type Props = {
		product: string;
		title: string;
		subject?: string | null;
		where?: string | null;
		indicator?: { tone: string; label: string; title: string; href: string } | null;
		/** What is deployed where the pages read, such as `v3 · 2h ago`, beside the indicator; `title` says more. */
		deployed?: { text: string; title: string } | null;
		/** After `where`, such as when the warehouse history last synced. */
		whereExtra?: Snippet;
		/**
		 * Live updates stopped, so the page may be behind: `updated` says since when, such as `updated 3m ago`, and
		 * `reconnect`, while the feed still retries, connects again now; without it the bar offers Reload.
		 */
		dropped?: { updated?: { text: string; title: string }; reconnect?: () => void } | null;
		/** Before the title on a phone's bar, where the sidebar is folded away, such as a demo's logo. */
		narrowMark?: Snippet;
		children?: Snippet;
	};
	let { product, title, subject, where = null, indicator = null, deployed = null, whereExtra, dropped = null, narrowMark, children }: Props = $props();
	const narrow = $derived(navDrawer.narrow);
</script>

<svelte:head><title>{pageTitle(product, title, subject)}</title></svelte:head>

<!-- Below 48rem the bar keeps the title, the server's dot, the page's actions and the theme. -->
<div class="app-topbar flex h-[52px] shrink-0 items-center border-b border-border {narrow ? 'gap-2 px-3' : 'gap-3 px-5'}">
	{#if narrow}
		<Button size="icon-bar" class="text-muted-foreground hover:text-foreground -ml-2" aria-label="Open navigation" aria-haspopup="dialog" aria-expanded={navDrawer.open} aria-controls="nav-drawer" data-testid="nav-menu" onclick={() => (navDrawer.open = true)}><MenuIcon /></Button>
		{@render narrowMark?.()}
		<h1 class="shrink-0 whitespace-nowrap text-[15px] font-semibold">{title}</h1>
	{:else}
		<h1 class="text-[15px] font-semibold">{title}</h1>
		{#if where}<span class="text-muted-foreground min-w-0 truncate text-[12.5px]" title={where}>{where}</span>{/if}
		{#if whereExtra}<span class="text-[var(--sb-text-faint)]">·</span>{@render whereExtra()}{/if}
	{/if}
	<div class="ml-auto flex items-center {narrow ? 'gap-2' : 'gap-2.5'}">
		{#if indicator}
			<span class="text-muted-foreground flex items-center gap-[7px] text-[12px]" data-testid="server-indicator" title={indicator.title}>
				<!-- A fixed slot, so a change of label doesn't shift the bar. -->
				{#if narrow}
					<a class="connection narrow" href={indicator.href} aria-label={indicator.label}><span class="h-[7px] w-[7px] rounded-full" style:background={indicator.tone}></span></a>
				{:else}
					<a class="connection" href={indicator.href}><span class="h-[7px] w-[7px] rounded-full" style:background={indicator.tone}></span>{indicator.label}</a>
				{/if}
				<!-- Beside the sidebar below 1024px the version would push a page's actions off the bar; its title still says. -->
				{#if deployed && !narrow}
					<span class="text-[var(--sb-text-faint)] max-lg:hidden">·</span>
					<span class="whitespace-nowrap max-lg:hidden" title={deployed.title} data-testid="deployed-version">{deployed.text}</span>
				{/if}
			</span>
		{/if}
		{#if dropped}
			<!-- A phone's bar keeps room for the page's actions: it offers Reconnect or Reload without the "updated" time. -->
			{#if dropped.updated && !narrow}<span class="text-muted-foreground whitespace-nowrap text-[12px]" title={dropped.updated.title}>{dropped.updated.text}</span>{/if}
			{#if dropped.reconnect}
				<Button variant="link" size="inline" class="text-[12px]" data-testid="reconnect" title="Connect for live updates now and read this page again" onclick={dropped.reconnect}>Reconnect</Button>
			{:else}
				<Button variant="link" size="inline" class="text-[12px]" data-testid="reload" title="Load the page again, reading everything afresh" onclick={() => window.location.reload()}>Reload</Button>
			{/if}
		{/if}
		{#if children}<span class="ml-1 flex items-center gap-2.5">{@render children()}</span>{/if}
		<Button size="icon-bar" class="text-muted-foreground hover:text-foreground" aria-label="Toggle theme" title="Toggle theme" onclick={toggleTheme}>
			{#if theme.value === 'dark'}<SunIcon />{:else}<MoonIcon />{/if}
		</Button>
	</div>
</div>

<style>
	.connection {
		color: inherit;
		display: inline-flex;
		min-width: 6.8em;
		align-items: center;
		justify-content: flex-end;
		gap: 7px;
	}
	.connection.narrow {
		min-width: 0;
	}
	.app-topbar {
		background: color-mix(in srgb, var(--background) 94%, transparent);
		backdrop-filter: blur(12px);
		/* The blur makes the bar its own layer; this keeps it and its popovers above the page. */
		position: relative;
		z-index: 20;
	}
</style>
