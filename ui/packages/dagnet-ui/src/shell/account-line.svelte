<script lang="ts">
	import ChevronUpIcon from '@lucide/svelte/icons/chevron-up';
	import { buttonVariants } from '@sqlstack/ui-kit/button/button.svelte';
	import * as DropdownMenu from '@sqlstack/ui-kit/dropdown-menu';

	// The signed-in person at the foot of the sidebar: their initials, name and role, and how they sign out, by a
	// link a trusted proxy owns or by ending this session.
	type Props = { name: string; role?: string | null; signOut?: { href: string } | { end: () => void } | null };
	let { name, role = null, signOut = null }: Props = $props();
	const item = 'px-3 py-1 text-[13px] font-normal text-[var(--sidebar-foreground)] hover:bg-[var(--sb-hover)] hover:text-foreground focus:bg-[var(--sb-hover)] focus:text-foreground';
	const row = 'text-[var(--sidebar-foreground)] flex items-center gap-2 px-2.5 py-1.5 text-[12.5px] before:content-[attr(data-initials)] before:bg-primary before:grid before:size-[22px] before:shrink-0 before:place-items-center before:rounded-(--radius) before:text-[10px] before:font-semibold before:text-white';

	const initials = $derived(
		name
			.split(/\s+/)
			.map((part) => part[0])
			.join('')
			.slice(0, 2)
			.toUpperCase()
	);
</script>

{#snippet identity()}
	<span class="truncate">{name}{#if role}<span class="text-muted-foreground"> · {role}</span>{/if}</span>
{/snippet}

{#if signOut}
	<DropdownMenu.Root>
		<DropdownMenu.Trigger class={buttonVariants({ variant: 'outline', size: 'bar', class: `${row} h-auto w-full justify-start bg-background text-left` })} data-initials={initials} data-testid="account" aria-label="Account menu for {name}{role ? `, ${role}` : ''}">
			{@render identity()}
			<ChevronUpIcon size={15} class="ml-auto shrink-0 text-muted-foreground" />
		</DropdownMenu.Trigger>
		<DropdownMenu.Content side="top" align="end" sideOffset={2} class="w-fit min-w-0 p-0.5" portalProps={{ disabled: true }}>
			{#if 'href' in signOut}
				{@const href = signOut.href}
				<DropdownMenu.Item class={item}>
					{#snippet child({ props })}<a {...props} {href} data-sveltekit-reload>Sign out</a>{/snippet}
				</DropdownMenu.Item>
			{:else}
				<DropdownMenu.Item class={item} onSelect={signOut.end}>Sign out</DropdownMenu.Item>
			{/if}
		</DropdownMenu.Content>
	</DropdownMenu.Root>
{:else}
	<div class={row} data-initials={initials} data-testid="account">{@render identity()}</div>
{/if}
