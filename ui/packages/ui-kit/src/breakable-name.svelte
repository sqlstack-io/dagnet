<script lang="ts">
	import { breakable } from './breakable';

	// A long identifier that wraps between its words, after `_ . [ / :`, and inside a word only when that word
	// alone is wider than its box, so nothing runs past the box's edge.
	// Lists with a known column width can skip the extra elements for names that fit on one line.
	let { text, fits = 0 }: { text: string; fits?: number } = $props();
	const parts = $derived(breakable(text));
</script>

{#if text.length <= fits}{text}{:else}<span class="bname [overflow-wrap:break-word] [word-break:normal]">{parts[0]}{#each parts.slice(1) as part}<wbr />{part}{/each}</span>{/if}
