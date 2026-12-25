<script lang="ts">
	// The sidebar's head: the product's logo, "by SQLStack" under it, and the running release beside it, faint and in
	// mono, unlike the deploy version the top bar shows. `home` makes the logo a link, as on a published demo.
	type Props = {
		product: string;
		logo: { light: string; dark: string };
		version?: { text: string; title: string } | null;
		home?: { href: string; title: string } | null;
	};
	let { product, logo, version = null, home = null }: Props = $props();
</script>

<div class="flex items-center gap-2 px-2 pb-4">
	{#snippet mark()}
		<img src={logo.light} alt={product} class="h-6 w-auto dark:hidden" />
		<img src={logo.dark} alt={product} class="hidden h-6 w-auto dark:block" />
	{/snippet}
	<span class="grid">
		{#if home}<a href={home.href} title={home.title} class="grid" data-testid="demo-home">{@render mark()}</a>{:else}{@render mark()}{/if}
		<a href="https://sqlstack.io" target="_blank" rel="noreferrer" class="ms-[34%] whitespace-nowrap font-display text-[11px] leading-[14px] font-medium text-[var(--sb-text-faint)] no-underline hover:text-foreground hover:underline" data-testid="by-sqlstack">by SQLStack</a>
	</span>
	{#if version}
		<span class="ml-auto self-start pt-1 font-mono text-[10px] tracking-wide text-[var(--sb-text-faint)]" title={version.title} data-testid="tool-version">{version.text}</span>
	{/if}
</div>
