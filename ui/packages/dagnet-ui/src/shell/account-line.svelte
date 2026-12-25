<script lang="ts">
	import Button from '@sqlstack/ui-kit/button/button.svelte';

	// The signed-in person at the foot of the sidebar: their initials, name and role, and how they sign out, by a
	// link a trusted proxy owns or by ending this session.
	type Props = { name: string; role?: string | null; signOut?: { href: string } | { end: () => void } | null };
	let { name, role = null, signOut = null }: Props = $props();

	const initials = $derived(
		name
			.split(/\s+/)
			.map((part) => part[0])
			.join('')
			.slice(0, 2)
			.toUpperCase()
	);
</script>

<div class="text-[var(--sidebar-foreground)] flex items-center gap-2 px-2.5 py-1.5 text-[12.5px]" data-testid="account">
	<span class="bg-primary grid h-[22px] w-[22px] shrink-0 place-items-center rounded-(--radius) text-[10px] font-semibold text-white">{initials}</span>
	<span class="truncate">{name}{#if role} · <span class="text-muted-foreground">{role}</span>{/if}</span>
	{#if signOut && 'href' in signOut}
		<Button variant="ghost" size="sm" class="ml-auto" href={signOut.href}>Sign out</Button>
	{:else if signOut}
		<Button variant="ghost" size="sm" class="ml-auto" onclick={signOut.end}>Sign out</Button>
	{/if}
</div>
