<script lang="ts" module>
	/** One place the pages can read: a location and its target, with a line under its name such as `dev · DuckDB`. */
	export type Scope = { id: string; name: string; detail: string };
</script>

<script lang="ts">
	import * as DropdownMenu from '@sqlstack/ui-kit/dropdown-menu';
	import ChevronsUpDownIcon from '@lucide/svelte/icons/chevrons-up-down';

	// The switcher at the top of the sidebar: where the pages read, and every other place the person may view.
	// `note` adds to a choice's line, such as its deployed version.
	type Props = { current: Scope | null; choices: readonly Scope[]; note?: (scope: Scope) => string; onchoose: (id: string) => void };
	let { current, choices, note = () => '', onchoose }: Props = $props();
</script>

<div class="switchers">
	<DropdownMenu.Root>
		<!-- raw-button: the sidebar's location switcher, a shared control styled here -->
		<DropdownMenu.Trigger class="switch" aria-label="Switch location" data-testid="location-picker">
			<span class="badge">{current?.name.slice(0, 1).toUpperCase() ?? '·'}</span>
			<span class="copy">
				<span class="value">{current?.name ?? '—'}</span>
				<small>{current ? current.detail : 'Location'}</small>
			</span>
			<ChevronsUpDownIcon size={13} class="chev" />
		</DropdownMenu.Trigger>
		<DropdownMenu.Content class="w-64">
			<DropdownMenu.Label>Locations</DropdownMenu.Label>
			<DropdownMenu.RadioGroup value={current?.id} onValueChange={(id) => id && onchoose(id)}>
				{#each choices as choice (choice.id)}
					<DropdownMenu.RadioItem value={choice.id}>
						<span class="flex min-w-0 flex-col">
							<span class="truncate">{choice.name}</span>
							<small class="text-muted-foreground text-[11px]">{choice.detail}{note(choice)}</small>
						</span>
					</DropdownMenu.RadioItem>
				{/each}
			</DropdownMenu.RadioGroup>
		</DropdownMenu.Content>
	</DropdownMenu.Root>
</div>

<style>
	.switchers {
		display: flex;
		flex-direction: column;
		overflow: hidden;
		margin-bottom: 12px;
		border: 1px solid var(--sidebar-border);
		border-radius: var(--radius);
	}
	.switchers :global(.switch) {
		display: flex;
		width: 100%;
		align-items: center;
		gap: 10px;
		padding: 7px 10px;
		text-align: left;
		font-size: 13px;
	}
	.switchers :global(.switch:hover),
	.switchers :global(.switch[data-state='open']) {
		background: var(--sb-hover);
	}
	.switchers :global(.chev) {
		margin-left: auto;
		flex-shrink: 0;
		color: var(--muted-foreground);
	}
	.badge {
		display: grid;
		width: 20px;
		height: 20px;
		flex-shrink: 0;
		place-items: center;
		border-radius: var(--radius);
		background: var(--secondary);
		color: var(--muted-foreground);
		font-size: 10px;
		font-weight: 600;
	}
	.copy {
		display: flex;
		min-width: 0;
		flex-direction: column;
		line-height: 1.2;
	}
	.copy small {
		color: var(--muted-foreground);
		font-size: 10.5px;
	}
	.value {
		overflow: hidden;
		font-weight: 500;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
