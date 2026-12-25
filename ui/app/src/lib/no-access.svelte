<script lang="ts">
	// What a page shows instead of its contents when the person's roles here don't hold the action it needs.
	let { what, requires }: { what: string; requires: string } = $props();
</script>

<div class="no-access">
	<p>You can't see {what} here.</p>
	<p class="hint">It needs a role with <code>{requires}</code> on this location. An admin can give you one.</p>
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
