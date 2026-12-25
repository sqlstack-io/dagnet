<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import RotateCcwIcon from '@lucide/svelte/icons/rotate-ccw';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import { groupedCount } from '@sqlstack/ui-kit/counts';

	// The run page's selection bar actions: one Rerun, which opens the run page's menu for the selection, the same menu
	// a right-click opens; and the selection on the plan page, when the app gives its address. `rerun` false leaves
	// Rerun out, such as where no run can start.
	let { count, onrerun, planHref = null, rerun = true }: { count: number; onrerun: (el: HTMLElement) => void; planHref?: string | null; rerun?: boolean } = $props();
</script>

{#if rerun}
	<Button size="sm" disabled={!count} title={count ? undefined : 'Select nodes first'} aria-haspopup="menu" onclick={(e) => onrerun(e.currentTarget as HTMLElement)} data-testid="rerun-selection">
		<RotateCcwIcon />Rerun {#if count}<span class="tabular-nums opacity-75">· {groupedCount(count)}</span>{/if}<ChevronDownIcon />
	</Button>
{/if}
{#if planHref}
	<a class="flex-none px-1.5 text-[12.5px] text-[var(--sb-text-faint)] hover:text-foreground hover:underline" href={planHref} data-testid="plan-these">Open in Plan…</a>
{/if}
