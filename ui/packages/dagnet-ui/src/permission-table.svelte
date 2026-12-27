<script lang="ts" generics="Action extends string">
	import type { Snippet } from 'svelte';

	let { groups, can, name }: {
		groups: { label: string; actions: Action[] }[];
		can: (action: Action) => boolean;
		name: Snippet<[Action]>;
	} = $props();
</script>

<!-- raw-table: a permission matrix grouped by risk, with one group label per block of rows -->
<table class="caps">
	<tbody>
		{#each groups as group (group.label)}
			{#each group.actions as action, i (action)}
				{@const allowed = can(action)}
				<tr class:off={!allowed}>
					<td class="risk">{i === 0 ? group.label : ''}</td>
					<td class="mark" title={allowed ? 'You can' : 'You can’t'}>{allowed ? '✓' : '—'}</td>
					<td>{@render name(action)}</td>
				</tr>
			{/each}
		{/each}
	</tbody>
</table>

<style>
	.caps {
		width: 100%;
		margin-top: 12px;
		border-collapse: collapse;
		font-size: 12.5px;
	}
	.caps td {
		padding: 3px 8px 3px 0;
		vertical-align: baseline;
	}
	.caps .risk {
		width: 100px;
		color: var(--sb-text-faint);
		font-size: 11.5px;
	}
	.caps .mark {
		width: 18px;
		color: var(--sb-success);
	}
	.caps tr.off td {
		color: var(--sb-text-faint);
	}
</style>
