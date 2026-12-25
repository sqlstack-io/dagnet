<script lang="ts">
	import Login from '@sqlstack/dagnet-ui/login.svelte';
	import { safeNext } from '@sqlstack/dagnet-ui/shell/next';
	import { page } from '$app/state';
	import dark from '$brand/dagnet-logo-dark.png';
	import light from '$brand/dagnet-logo-light.png';
	import { keysOnly, loginWithPassword, PRODUCT, to } from '$lib/app';

	function onSignedIn() {
		window.location.assign(to(safeNext(page.url.searchParams.get('next'))));
	}
</script>

<Login brand={{ name: PRODUCT, logos: { light, dark } }} {keysOnly} {loginWithPassword} {onSignedIn}>
	{#snippet after()}
		<p class="text-muted-foreground mt-2 text-[12.5px]">Anyone can read the server's <a class="text-[var(--primary)]" href={to('/status')} data-testid="status-link">Status</a> without signing in.</p>
	{/snippet}
</Login>
