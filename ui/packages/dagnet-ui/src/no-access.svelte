<script lang="ts">
	// What a page shows instead of its contents when the person's roles here don't hold an action it needs.
	let { what, requires }: { what: string; requires: string | string[] } = $props();
	const actions = $derived(Array.isArray(requires) ? requires : [requires]);
</script>

<div class="no-access">
	<p>You can't see {what} here.</p>
	<p class="hint">It needs a role with {#each actions as action, i (action)}{#if i}{' '}or{' '}{/if}<code>{action}</code>{/each} on this location. An admin can give you one.</p>
</div>

<style>
	.no-access {
		padding: 48px 24px;
		color: var(--text-muted);
	}
	.no-access p {
		margin: 0 0 6px;
	}
	.hint {
		font-size: 13px;
	}
</style>
