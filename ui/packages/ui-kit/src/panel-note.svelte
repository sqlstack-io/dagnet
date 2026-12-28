<script lang="ts">
	import type { Snippet } from 'svelte';
	let { error = false, children }: { error?: boolean; children: Snippet } = $props();
</script>

<p class="text-xs {error ? 'text-[var(--sb-error)]' : 'text-muted-foreground'}" role={error ? 'alert' : undefined}>{@render children()}</p>
