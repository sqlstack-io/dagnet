<script lang="ts">
	import { page } from '$app/state';
	import PersonView from '@sqlstack/dagnet-ui/people-page/person-view.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { PRODUCT } from '$lib/app';
	import { usePeople } from '$lib/people';

	usePeople();
	const name = $derived(page.params.name ?? '');
</script>

<Topbar product={PRODUCT} title="People" subject="{name} · People" />
<PersonView {name} />
