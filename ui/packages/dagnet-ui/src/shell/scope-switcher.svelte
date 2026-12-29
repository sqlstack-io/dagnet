<script lang="ts" module>
	/** One place the pages can read: a location and its target, with a line under its name such as `dev · DuckDB`. */
	export type Scope = { id: string; name: string; detail: string };
</script>
<script lang="ts">
	import * as DropdownMenu from '@sqlstack/ui-kit/dropdown-menu';
	import PanelNote from '@sqlstack/ui-kit/panel-note.svelte';
	import ChevronsUpDownIcon from '@lucide/svelte/icons/chevrons-up-down';
	import GitBranchIcon from '@lucide/svelte/icons/git-branch';
	import SearchIcon from '@lucide/svelte/icons/search';
	import ArrowRightIcon from '@lucide/svelte/icons/arrow-right';
	import type { components } from '../schema';
	import { formatAgo } from '@sqlstack/ui-kit/time';
	type Props = {
		current: Scope | null;
		choices: readonly Scope[];
		note?: (scope: Scope) => string;
		onchoose: (id: string) => void;
		onlocations?: () => void;
		snapshots?: components['schemas']['SnapshotNames'];
		snapshotError?: string | null;
		selected?: string;
		onpick?: (name: string) => void;
		now?: number;
	};
	const DEFAULT = 'default';
	// Mount the portal on first use, then leave focus restoration and closing transitions to the menu.
	let opened = $state(false);
	let { current, choices, note = () => '', onchoose, onlocations, snapshots, snapshotError, selected = DEFAULT, onpick, now }: Props = $props();
	const deployed = $derived(snapshots?.snapshots.find(s => s.name === DEFAULT));
	const named = $derived((snapshots?.snapshots ?? []).filter(s => s.name !== DEFAULT).sort((a, b) => Number(b.name === selected) - Number(a.name === selected)));
	const viewed = $derived(named.find(s => s.name === selected));
	/** A name in two parts, so one too long for the sidebar loses its middle and keeps the end that tells it from its neighbours. */
	const TAIL = 8;
	const parts = (name: string) => (name.length > TAIL * 2 ? [name.slice(0, -TAIL), name.slice(-TAIL)] : [name, '']);
	/** From this many names the menu gets a find box; under it the whole list is in view anyway. */
	const FIND_FROM = 7;
	let find = $state('');
	let findBox = $state<HTMLInputElement | null>(null);
	const wanted = $derived(find.trim().toLowerCase());
	const shown = $derived(named.filter((s) => !wanted || `${s.name} ${s.branch ?? "unknown"}`.toLowerCase().includes(wanted)));
	/** Typing anywhere in the open menu goes to the find box, and never to the menu's own jump-to-letter. */
	function typing(e: KeyboardEvent) {
		if (!findBox) return;
		const letter = e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey;
		if (letter && document.activeElement !== findBox) findBox.focus();
		if (letter || (e.target === findBox && !['ArrowDown', 'ArrowUp', 'Escape', 'Enter', 'Tab'].includes(e.key))) e.stopPropagation();
	}
	/** A menu taller than this, or than the room under its switcher, scrolls inside. One with a find box keeps one width, so it holds still while its list narrows. */
	const MENU = 'w-auto max-w-[min(30rem,95vw)] min-w-64 max-h-[min(27rem,var(--bits-dropdown-menu-content-available-height))]';
	/** A menu row: the picked one is tinted like the sidebar's active page and its tick takes the accent. */
	const ROW = 'gap-2.5 py-2 text-[13px] data-[state=checked]:bg-[var(--sidebar-accent)] [&_[data-slot=dropdown-menu-radio-item-indicator]]:text-primary';
</script>

{#snippet name(text: string, named: boolean)}
	{@const [head, tail] = parts(text)}
	<span class="value" class:snapshot={named} title={text}><span class="head">{head}</span>{#if tail}<span class="tail">{tail}</span>{/if}</span>
{/snippet}

{#if choices.length > 1 || onlocations || snapshots || onpick}
<div class="switchers">
	<!-- Sizes the sidebar to the longest location name, up to its limit. Snapshot names don't count: they come and go with
	     every publish, and a sidebar that moved with them would move under the reader. -->
	{#if onpick || snapshots}
		<div class="sizer" aria-hidden="true">
			{#each choices as location (location.id)}<span>{location.name}</span>{/each}
		</div>
	{/if}
	<DropdownMenu.Root onOpenChange={(open) => { if (open) opened = true; }}>
		<!-- raw-button: the sidebar's two-line location selector -->
		<DropdownMenu.Trigger class="switch" data-initial={current?.name.slice(0, 1).toUpperCase() ?? '·'} aria-label="Switch location" data-testid="location-picker">
			<span class="copy">
				{@render name(current?.name ?? '—', false)}
				<small>{current ? current.detail : 'Location'}</small>
			</span>
			<ChevronsUpDownIcon size={13} class="chev" />
		</DropdownMenu.Trigger>
		{#if opened}
		<DropdownMenu.Content class={MENU}>
			<DropdownMenu.Label>Locations</DropdownMenu.Label>
			<DropdownMenu.RadioGroup value={current?.id} onValueChange={(id) => id && onchoose(id)}>
				{#each choices as location (location.id)}
					<DropdownMenu.RadioItem value={location.id} class={ROW}>
						<span class="badge" class:named={location.id === current?.id}>{location.name.slice(0, 1).toUpperCase()}</span>
						<span class="flex min-w-0 flex-1 flex-col">
							{@render name(location.name, false)}
							<small class="text-muted-foreground text-[11px]">
								{location.detail}{note(location)}
							</small>
						</span>
						{#if location.id === current?.id && deployed?.generation}<span class="ver" title={`Version ${deployed.generation} is deployed`}>v{deployed.generation}</span>{/if}
					</DropdownMenu.RadioItem>
				{/each}
			</DropdownMenu.RadioGroup>
			{#if onlocations}
			<DropdownMenu.Separator />
			<DropdownMenu.Item class="text-muted-foreground gap-2 text-[12px]" onSelect={onlocations}>
				All locations <ArrowRightIcon size={12} class="ml-auto" />
			</DropdownMenu.Item>
			{/if}
		</DropdownMenu.Content>
		{/if}
	</DropdownMenu.Root>
	{#if onpick && !snapshots}
		<div class="switch snap off">
			<span class="badge"><GitBranchIcon size={12} /></span>
			{#if snapshotError}
				<PanelNote error>Couldn't load snapshots: {snapshotError}</PanelNote>
			{:else}
				<PanelNote>Loading snapshots…</PanelNote>
			{/if}
		</div>
	{:else if snapshots?.allow_named_snapshots}
		<DropdownMenu.Root onOpenChange={() => (find = '')}>
			<!-- raw-button: match the adjacent two-line location selector without widening the sidebar -->
			<DropdownMenu.Trigger class="switch snap" aria-label="Switch snapshot" data-testid="snapshot-switch">
				<span class="badge" class:named={!!viewed}><GitBranchIcon size={12} /></span>
				<span class="copy">
					<span data-testid="viewed-snapshot" class="contents">{@render name(selected, !!viewed)}</span>
					<small title={viewed?.branch ?? undefined}>{viewed ? `version ${viewed.generation} · branch ${viewed.branch ?? "unknown"}` : `Snapshot · ${named.length} named`}</small>
				</span>
				<ChevronsUpDownIcon size={13} class="chev" />
			</DropdownMenu.Trigger>
			<DropdownMenu.Content class={`${MENU} ${named.length >= FIND_FROM ? 'w-[26rem]' : ''}`} onkeydowncapture={typing}>
					<div class="menu-head">
						<DropdownMenu.Label class="flex items-baseline gap-3">Snapshot of {current?.name}{#if named.length >= FIND_FROM}<span class="count">{named.length} named</span>{/if}</DropdownMenu.Label>
						{#if named.length >= FIND_FROM}
							<label class="find"><SearchIcon size={13} /><input bind:this={findBox} bind:value={find} placeholder="Find a snapshot or branch" aria-label="Find a snapshot" data-testid="snapshot-find" /></label>
						{/if}
					</div>
					<DropdownMenu.RadioGroup value={selected} onValueChange={(name) => name && onpick?.(name)}>
						<DropdownMenu.RadioItem value={DEFAULT} class={ROW}>
							<span class="badge" class:named={!viewed}><GitBranchIcon size={12} /></span>
							<span class="flex min-w-0 flex-1 flex-col">
								<span class="menu-name">{DEFAULT}</span>
								<small class="text-muted-foreground text-[11px]">What schedules and sensors run</small>
							</span>
							{#if deployed?.generation}<span class="ver">v{deployed.generation}</span>{/if}
						</DropdownMenu.RadioItem>
						{#each shown as s (s.name)}
							<DropdownMenu.RadioItem value={s.name} class={`${ROW} data-[disabled]:opacity-100 data-[disabled]:text-muted-foreground`} disabled={s.generation == null} title={s.generation == null ? `Its only publish didn't compile, so there is nothing to show: ${s.last_error}` : `Published from branch ${s.branch ?? "unknown"}`}>
								<span class="badge" class:named={viewed?.name === s.name}><GitBranchIcon size={12} /></span>
								<span class="flex min-w-0 flex-1 flex-col">
									<span class="menu-name">{s.name}</span>
									<small class="text-muted-foreground text-[11px] [overflow-wrap:anywhere]">
										{#if s.generation == null}<span class="problems">Didn't compile</span>{:else}branch {s.branch ?? "unknown"} · {formatAgo(s.published_at, now ?? Date.now())}{/if}
									</small>
								</span>
								{#if s.generation != null}<span class="ver">v{s.generation}</span>{/if}
							</DropdownMenu.RadioItem>
						{/each}
					</DropdownMenu.RadioGroup>
					{#if wanted && !shown.length}<p class="text-muted-foreground px-2 py-2 text-[12px]">No snapshot or branch has "{find.trim()}" in its name.</p>{/if}
					<div class="menu-foot">
						<DropdownMenu.Separator />
						<p class="text-muted-foreground px-2 py-1.5 text-[11.5px]">{named.length ? '' : 'No named snapshots yet. '}<code class="foot-code">dgn publish</code> on a branch adds one.</p>
					</div>
			</DropdownMenu.Content>
		</DropdownMenu.Root>
	{:else if snapshots && current}
		<div class="switch snap off" data-testid="snapshot-off">
			<span class="badge"><GitBranchIcon size={12} /></span>
			<span class="copy">
				<span class="value">{DEFAULT}</span>
				<small>Named snapshots are off for {current.detail}.</small>
			</span>
			<!-- Keep the locked indicator local: location-only shells never need a lock module. -->
			<svg class="chev" aria-hidden="true" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor">
				<rect x="1.5" y="5.5" width="9" height="5.5" rx="1" />
				<path d="M3.5 5.5V3.5a2.5 2.5 0 0 1 5 0v2" />
			</svg>
		</div>
	{/if}
</div>
{/if}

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
	.switchers :global(.switch[data-initial])::before {
		content: attr(data-initial);
	}
	.switchers :global(.switch[data-initial])::before,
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
		/* The shown name never sets the width: the sizer does, for every name at once. */
		flex: 1;
		contain: inline-size;
		min-width: 0;
		flex-direction: column;
		line-height: 1.2;
	}
	.copy small {
		overflow: hidden;
		color: var(--muted-foreground);
		font-size: 10.5px;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.value.snapshot {
		color: var(--primary);
		font-weight: 600;
	}
	.switchers :global(.snap) {
		min-height: 55px;
		gap: 7px;
		border-top: 1px solid var(--sidebar-border);
	}
	.switchers :global(.snap .value) {
		font-family: var(--font-mono, ui-monospace, monospace);
		font-size: 12px;
	}
	.switchers :global(.snap.off) {
		cursor: default;
	}
	.off .copy small {
		white-space: normal;
		overflow-wrap: anywhere;
	}
	.switchers :global(.snap.off .value) {
		color: var(--muted-foreground);
	}
	.badge.named {
		background: color-mix(in srgb, var(--primary) 22%, var(--secondary));
		color: var(--primary);
	}
	.value {
		display: flex;
		min-width: 0;
		font-weight: 500;
		white-space: pre;
	}
	.sizer {
		display: flex;
		height: 0;
		flex-direction: column;
		overflow: hidden;
		/* A row's padding, badge, chevron and their gaps. */
		padding: 0 calc(10px + 13px + 10px) 0 calc(10px + 20px + 10px);
		visibility: hidden;
	}
	.sizer span {
		font-size: 13px;
		font-weight: 600;
		white-space: nowrap;
	}
	/* The heading and foot line stay put while a long list scrolls between them; they cover the panel's own padding. */
	.menu-head,
	.menu-foot {
		position: sticky;
		z-index: 1;
		margin: 0 -4px;
		background: var(--popover);
		padding: 0 4px;
	}
	.menu-head {
		top: -4px;
		margin-top: -4px;
		padding-top: 4px;
	}
	.menu-foot {
		bottom: -4px;
		margin-bottom: -4px;
		padding-bottom: 4px;
	}
	.count {
		margin-left: auto;
		color: var(--sb-text-faint, var(--muted-foreground));
		font-size: 11px;
		font-weight: 400;
	}
	.find {
		display: flex;
		align-items: center;
		gap: 7px;
		margin: 2px 4px 6px;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		padding: 0 8px;
		color: var(--muted-foreground);
	}
	.find:focus-within {
		border-color: var(--ring);
	}
	.find input {
		min-width: 0;
		flex: 1;
		border: 0;
		background: transparent;
		padding: 6px 0;
		color: var(--foreground);
		font-size: 12.5px;
		outline: none;
	}
	.ver {
		flex-shrink: 0;
		border-radius: 4px;
		background: var(--secondary);
		padding: 1px 5px;
		color: var(--muted-foreground);
		font-family: var(--font-mono, ui-monospace, monospace);
		font-size: 10.5px;
	}
	.problems {
		color: var(--destructive);
	}
	.foot-code {
		color: var(--foreground);
		font-family: var(--font-mono, ui-monospace, monospace);
		font-size: 11px;
	}
	.menu-name {
		overflow-wrap: anywhere;
		white-space: normal;
		font-weight: 500;
		font-family: var(--font-mono, ui-monospace, monospace);
		font-size: 12.5px;
	}
	.head {
		overflow: hidden;
		min-width: 2ch;
		text-overflow: ellipsis;
	}
	.tail {
		flex-shrink: 0;
	}
</style>
