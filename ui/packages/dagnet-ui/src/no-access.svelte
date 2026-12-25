<script lang="ts">
	import LockIcon from '@lucide/svelte/icons/lock';

	// What a page shows instead of its contents when the person's roles here don't hold an action it needs.
	// `label` names an action in words, such as "Run jobs" for `job.run`; without it the action shows as written.
	let { what, requires, label }: { what: string; requires: string | string[]; label?: (action: string) => string } = $props();
	const actions = $derived(Array.isArray(requires) ? requires : [requires]);
</script>

<div class="grid min-h-0 flex-1 place-items-center p-8">
	<div class="max-w-md text-center">
		<div class="text-muted-foreground mx-auto mb-3 grid h-9 w-9 place-items-center rounded-md border border-border">
			<LockIcon size={16} />
		</div>
		<h2 class="text-[14px] font-semibold">You don't have access to {what}</h2>
		<p class="text-muted-foreground mt-1.5 text-[13px]">
			Ask an administrator for a role that allows
			{#each actions as action, i (action)}{#if i}&nbsp;or{' '}{/if}{#if label}“{label(action)}” (<code>{action}</code>){:else}<code>{action}</code>{/if}{/each}.
		</p>
	</div>
</div>
