<script lang="ts">
	import ChangeFeed from '@sqlstack/dagnet-ui/change-feed.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { PRODUCT, to } from '$lib/app';
	import { useNow } from '$lib/now.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { listSnapshots, nodeChangeGroups } from '$lib/snapshots';

	const changes = createResource(listSnapshots, ['snapshot', 'runs']);
	const now = useNow();
</script>

<Topbar product={PRODUCT} title="Snapshots" />
<ChangeFeed
	{changes}
	now={now.value}
	{to}
	nodeHref={(node) => (node.op === 'removed' ? null : to(`/nodes/${encodeURIComponent(node.key)}`))}
	linkRoles={place.can('role.assign')}
	{nodeChangeGroups}
/>
