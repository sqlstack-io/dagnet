<script lang="ts">
	// What the Plan page shows before a command is entered: what it asks for, and starting points that fill the command.
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import CornerDownLeftIcon from '@lucide/svelte/icons/corner-down-left';
	import type { Component } from 'svelte';

	/** A starting point: what it plans, and the command it puts in the box; `open` leaves it for suggestions to finish. */
	export type PlanStarter = { label: string; about: string; command: string; open: boolean; icon: Component<{ size?: number }> };

	let {
		binary,
		icon: Icon,
		starters,
		whole,
		onstart,
		onwhole
	}: {
		/** The product's command, as a person types it. */
		binary: string;
		/** The Plan page's icon, as the navigation shows it. */
		icon: Component<{ size?: number }>;
		starters: PlanStarter[];
		/** The verb of a command that has nothing but its verb, which plans the whole project once asked. */
		whole: string | null;
		/** Puts a command in the box; `open` leaves the caret where suggestions follow, with them open. */
		onstart: (command: string, open: boolean) => void;
		onwhole: () => void;
	} = $props();
</script>

<div class="empty" data-testid="plan-empty">
	<!-- The lead keeps its height when it turns into the whole-project question, so nothing under it moves. -->
	<div class="lead">
		<div class="badge"><Icon size={16} /></div>
		{#if whole}
			<h2><code>{binary} {whole}</code> plans the whole project</h2>
			<p><Button variant="outline" size="sm" onclick={onwhole} data-testid="plan-whole"><CornerDownLeftIcon />Plan whole project</Button><span>or add a selection</span></p>
		{:else}
			<h2>Enter a command to plan</h2>
			<p aria-hidden="true"></p>
		{/if}
	</div>
	<div class="col">
		{#each starters as s (s.label)}
			<!-- raw-button: a starting point, which fills the command box -->
			<button class="row" onclick={() => onstart(s.command, s.open)} data-testid="plan-starter">
				<s.icon size={15} />
				<span class="text">
					<span class="what">{s.label}<span class="about">{s.about}</span></span>
					<!-- The command whole, wrapping where it has to; a faint "…" where it is left open. -->
					<code class="command">{s.command.trimEnd()}{#if s.open}<i> …</i>{/if}</code>
				</span>
			</button>
		{/each}
	</div>
</div>

<style>
	.empty {
		display: flex;
		width: min(520px, 100%);
		flex-direction: column;
		gap: 20px;
		margin: 0 auto;
		padding: min(9vh, 72px) 0 8px;
	}
	.lead {
		display: flex;
		min-height: 62px;
		flex-direction: column;
		align-items: center;
		gap: 6px;
		text-align: center;
	}
	.badge {
		display: grid;
		width: 36px;
		height: 36px;
		margin-bottom: 6px;
		place-items: center;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		color: var(--muted-foreground);
	}
	h2 {
		margin: 0;
		color: var(--foreground);
		font-size: 15px;
		font-weight: 600;
	}
	h2 code {
		font-family: var(--font-mono);
		font-size: 13.5px;
	}
	.lead p {
		display: flex;
		min-height: 28px;
		align-items: center;
		gap: 10px;
		margin: 0;
		color: var(--muted-foreground);
		font-size: 12.5px;
	}
	.col {
		display: flex;
		min-width: 0;
		flex-direction: column;
	}
	.row {
		display: flex;
		width: 100%;
		align-items: flex-start;
		gap: 11px;
		padding: 9px 10px;
		border-radius: var(--radius);
		text-align: left;
	}
	.row > :global(svg) {
		flex: none;
		margin-top: 2px;
		color: var(--muted-foreground);
	}
	.row:hover,
	.row:focus-visible {
		background: var(--sb-hover);
		outline: none;
		box-shadow: inset 2px 0 0 var(--primary);
	}
	.text {
		display: flex;
		min-width: 0;
		flex: 1;
		flex-direction: column;
		gap: 3px;
	}
	.what {
		color: var(--foreground);
		font-size: 13px;
		font-weight: 500;
	}
	.about {
		margin-left: 8px;
		color: var(--muted-foreground);
		font-size: 12px;
		font-weight: 400;
	}
	.command {
		color: var(--muted-foreground);
		font-family: var(--font-mono);
		font-size: 11.5px;
		overflow-wrap: anywhere;
	}
	.command i {
		color: var(--sb-text-faint);
		font-style: normal;
	}
	@media (max-width: 767px) {
		.about {
			display: block;
			margin: 2px 0 0;
		}
		.row {
			min-height: 40px;
		}
	}
</style>
