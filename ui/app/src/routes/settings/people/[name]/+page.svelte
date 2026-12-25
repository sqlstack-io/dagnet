<script lang="ts">
	import { page } from '$app/state';
	import PersonView from '@sqlstack/dagnet-ui/people-page/person-view.svelte';
	import Topbar from '$lib/components/app-topbar.svelte';
	import { PRODUCT } from '$lib/app';
	import { usePeople } from '$lib/people';

	usePeople();
	const name = $derived(page.params.name ?? '');
</script>

<Topbar title="People" subject="{name} · People" />
<PersonView {name} />
