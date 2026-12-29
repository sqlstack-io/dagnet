<script module lang="ts">
	export type Approval = { title: string; body: string; confirm: string; answer(accepted: boolean): void };
</script>

<script lang="ts">
	import type { Component } from 'svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import Modal from '@sqlstack/ui-kit/modal.svelte';

	// Asks before an action; a destructive one has the only red button, here. Errors stay in the dialog.
	type Props = {
		approval?: Approval | null;
		open: boolean;
		title: string;
		body: string;
		/** A short question's icon: the body and note then sit under the title in a compact dialog. */
		icon?: Component<{ size?: number }>;
		/** A quieter line under the body of a dialog with an icon, such as the version a rerun may move to. */
		note?: string | null;
		confirm: string;
		destructive?: boolean;
		/** The action can't be taken now; the dialog says why in its body. */
		disabled?: boolean;
		onconfirm: () => Promise<unknown>;
		onclose: () => void;
	};
	let { open, approval, title, body, icon, note = null, confirm, destructive = false, disabled = false, onconfirm, onclose }: Props = $props();
	const compact = $derived(!!icon && !approval);
	function close() {
		error = null;
		approval?.answer(false);
		onclose();
	}

	let busy = $state(false);
	let error = $state<string | null>(null);
	async function run() {
		busy = true;
		error = null;
		try {
			await onconfirm();
			onclose();
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		} finally {
			busy = false;
		}
	}
</script>

{#snippet lead()}<span class="lead">{body}</span>{#if note}<span class="lead note">{note}</span>{/if}{/snippet}
{#snippet glyph()}{#if icon}{@const Icon = icon}<Icon size={16} />{/if}{/snippet}

<Modal {open} title={approval?.title ?? title} description={compact ? lead : undefined} icon={compact ? glyph : undefined} {compact} onclose={close} testid="confirm-dialog">
	{#if !compact}<p class="body">{approval?.body ?? body}</p>{/if}
	{#if error}<p class="err" role="alert">{error}</p>{/if}
	{#snippet footer()}
		<Button size="sm" variant="ghost" onclick={close}>Cancel</Button>
		{#if approval}
			<Button size="sm" variant="default" onclick={() => { approval?.answer(true); onclose(); }}>{approval.confirm}</Button>
		{:else}
			<Button size="sm" variant={destructive ? 'destructive' : 'default'} disabled={busy || disabled} onclick={run}>{busy ? 'Working…' : confirm}</Button>
		{/if}
	{/snippet}
</Modal>

<style>
	.body {
		margin: 0;
		font-size: 13px;
		line-height: 1.55;
	}
	.lead {
		display: block;
		color: var(--foreground);
		font-size: 13px;
		line-height: 1.55;
	}
	.lead.note {
		margin-top: 3px;
		color: var(--muted-foreground);
		font-size: 12.5px;
	}
	.err {
		margin: 0;
		color: var(--sb-error);
		font-size: 12.5px;
	}
</style>
