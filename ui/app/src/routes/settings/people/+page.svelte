<script lang="ts">
	import PeopleView from '@sqlstack/dagnet-ui/people-page/people-view.svelte';
	import Topbar from '$lib/components/app-topbar.svelte';
	import { PRODUCT } from '$lib/app';
	import { usePeople } from '$lib/people';

	usePeople();
</script>

<Topbar title="People" />
<PeopleView />
