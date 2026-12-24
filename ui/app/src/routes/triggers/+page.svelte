<script lang="ts">
	import TriggerList from '@sqlstack/dagnet-ui/trigger-list.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { PRODUCT, openRow, to } from '$lib/app';
	import { listTriggers } from '$lib/jobs';
	import { TRIGGER_CHANGES_REFUSED, triggerKindHelp, triggerKindLabel } from '$lib/labels';
	import { createResource } from '$lib/resource.svelte';
	import { useNow } from '$lib/now.svelte';

	const triggers = createResource(listTriggers, ['triggers', 'ticks', 'runs']);
	const now = useNow();
</script>

<Topbar product={PRODUCT} title="Triggers" />
<TriggerList {triggers} {openRow} {to} now={now.value} canToggle={false} refusal={TRIGGER_CHANGES_REFUSED} canSkip={false} {triggerKindHelp} {triggerKindLabel} setStates={() => null} resetDefault={() => null} />
