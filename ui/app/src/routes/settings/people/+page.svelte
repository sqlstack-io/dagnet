<script lang="ts">
	import PeopleView from '@sqlstack/dagnet-ui/people-page/people-view.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { PRODUCT } from '$lib/app';
	import { usePeople } from '$lib/people';

	usePeople();
</script>

<Topbar product={PRODUCT} title="People" />
<PeopleView />
