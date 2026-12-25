<script lang="ts">
	import './layout.css';
	import { onMount } from 'svelte';
	import { afterNavigate, beforeNavigate, goto } from '$app/navigation';
	import { page, updated } from '$app/state';
	import AppNav from '@sqlstack/dagnet-ui/shell/app-nav.svelte';
	import { navDrawer } from '@sqlstack/dagnet-ui/shell/nav-drawer.svelte';
	import Sidebar from '@sqlstack/dagnet-ui/sidebar.svelte';
	import logoForDark from '$brand/dagnet-logo-dark.png';
	import logoForLight from '$brand/dagnet-logo-light.png';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import Loading from '@sqlstack/ui-kit/loading.svelte';
	import CheckCircleIcon from '@lucide/svelte/icons/circle-check';
	import ClockIcon from '@lucide/svelte/icons/clock-3';
	import DatabaseIcon from '@lucide/svelte/icons/database';
	import GitBranchIcon from '@lucide/svelte/icons/git-branch';
	import GitCompareIcon from '@lucide/svelte/icons/git-compare';
	import LayoutDashboardIcon from '@lucide/svelte/icons/layout-dashboard';
	import ListIcon from '@lucide/svelte/icons/list';
	import MapPinIcon from '@lucide/svelte/icons/map-pin';
	import PlayIcon from '@lucide/svelte/icons/play';
	import PuzzleIcon from '@lucide/svelte/icons/puzzle';
	import ScrollTextIcon from '@lucide/svelte/icons/scroll-text';
	import ShieldIcon from '@lucide/svelte/icons/shield';
	import SquareTerminalIcon from '@lucide/svelte/icons/square-terminal';
	import UsersIcon from '@lucide/svelte/icons/users';
	import WrenchIcon from '@lucide/svelte/icons/wrench';
	import { useLayoutWorker } from '@sqlstack/dagnet-ui/lineage/graph-flow.svelte';
	import { setGraphHost } from '@sqlstack/dagnet-ui/lineage/graph-host';
	import LayoutWorker from '@sqlstack/dagnet-ui/lineage/layout.worker?worker';
	import { VOCABULARY } from '$lib/catalog';
	import { countProblems } from '$lib/health';
	import { useNow } from '$lib/now.svelte';
	import { startSelection } from '$lib/selection';
	import { createResource } from '$lib/resource.svelte';
	import { appPath, health, healthReads, PRODUCT, to } from '$lib/app';
	import { person } from '$lib/person.svelte';
	import { place } from '$lib/place.svelte';

	let { children } = $props();

	// What every page's graphs and selection bar read of the app.
	const now = useNow();
	setGraphHost({
		get now() {
			return now.value;
		},
		to,
		icons: VOCABULARY.icons
	});
	useLayoutWorker(() => new LayoutWorker());
	startSelection();

	const path = $derived(appPath(page.url.pathname));
	/** SQLBuild's navigation without its warehouse pages (Cost, Connections); Settings shows only the pages the person's roles let them use. */
	const NAV = $derived([
		{ section: null, items: [{ label: 'Overview', href: '/', icon: LayoutDashboardIcon }] },
		{
			section: 'Build',
			items: [
				{ label: 'Lineage', href: '/lineage', icon: GitBranchIcon },
				{ label: 'Catalog', href: '/catalog', icon: DatabaseIcon },
				{ label: 'Checks', href: '/checks', icon: CheckCircleIcon },
				{ label: 'Changes', href: '/changes', icon: GitCompareIcon }
			]
		},
		{
			section: 'Operate',
			items: [
				{ label: 'Plan', href: '/plan', icon: SquareTerminalIcon },
				{ label: 'Runs', href: '/runs', icon: ListIcon },
				{ label: 'Jobs', href: '/jobs', icon: PlayIcon },
				{ label: 'Triggers', href: '/triggers', icon: ClockIcon }
			]
		},
		{
			section: 'Platform',
			items: [
				{ label: 'Locations', href: '/locations', icon: MapPinIcon, badge: { value: (c: Counts) => c.openProblems, tone: 'problems' as const } },
				{ label: 'Providers', href: '/providers', icon: PuzzleIcon },
				{ label: 'Maintenance', href: '/maintenance', icon: WrenchIcon }
			]
		},
		{
			section: 'Settings',
			settings: true,
			items: [
				...(place.can('user.manage') || place.can('role.assign') ? [{ label: 'People', href: '/settings/people', icon: UsersIcon }] : []),
				...(place.can('role.assign') ? [{ label: 'Roles', href: '/settings/roles', icon: ShieldIcon }] : []),
				...(place.can('audit.view') ? [{ label: 'Audit log', href: '/settings/audit', icon: ScrollTextIcon }] : [])
			]
		}
	]);
	type Counts = { openProblems: number };
	/** The server's open problems, the badge on Locations. */
	const problemCount = createResource(() => countProblems(Date.now()), ['location_health', 'ticks', 'runs'], { serverWide: true, everyMs: 30_000 });
	const counts = $derived<Counts | null>(problemCount.data === undefined ? null : { openProblems: problemCount.data });
	/** Status is public: it shows without a session. */
	const statusPage = $derived(path === '/status');

	onMount(() => {
		health.start(healthReads);
		if (path !== '/login') void person.start();
	});
	$effect(() => {
		if (person.signedOut && path !== '/login' && !statusPage) void goto(to(`/login?next=${encodeURIComponent(path + page.url.search)}`));
	});
	afterNavigate(() => (navDrawer.open = false));

	// After a new build is published, this tab's code points at files that build replaced, so the
	// next page opens with a full load rather than drawing unstyled first.
	beforeNavigate(({ willUnload, from, to: next }) => {
		if (!updated.current || willUnload || !next?.url || next.route.id === from?.route.id) return;
		location.href = next.url.href;
	});
</script>

{#if path === '/login'}
	{@render children()}
{:else}
	<div class="flex h-screen overflow-hidden">
		<AppNav>
			{#snippet sidebar()}
				<Sidebar groups={person.bootstrap ? NAV : []} {path} {to} {counts} blocked={false} problemsTone="var(--sb-warning)" showGeneral={false} showStatus>
					{#snippet header()}
						<div class="flex items-center gap-2 px-2 pb-4">
							<img src={logoForLight} alt={PRODUCT} class="h-6 w-auto dark:hidden" />
							<img src={logoForDark} alt={PRODUCT} class="hidden h-6 w-auto dark:block" />
						</div>
						{#if place.choices.length > 1}
							<label class="block px-2 pb-3 text-[12px] text-[var(--sidebar-foreground)]">
								<span class="sr-only">Location</span>
								<select class="w-full rounded border border-[var(--sidebar-border)] bg-transparent px-2 py-1" value={place.current?.location_id} onchange={(e) => place.choose(e.currentTarget.value)} data-testid="location-picker">
									{#each place.choices as choice (choice.location_id)}
										<option value={choice.location_id}>{choice.name} · {choice.target}</option>
									{/each}
								</select>
							</label>
						{/if}
					{/snippet}
					{#snippet account()}
						{#if person.bootstrap}
							<div class="flex items-center gap-2 px-2.5 py-1.5 text-[12.5px] text-[var(--sidebar-foreground)]" data-testid="account">
								<span class="truncate">{person.bootstrap.display_name ?? person.bootstrap.access.name}</span>
								{#if person.signOut?.kind === 'link'}
									<Button variant="ghost" size="sm" class="ml-auto" href={person.signOut.href}>Sign out</Button>
								{:else if person.signOut?.kind === 'session'}
									<Button variant="ghost" size="sm" class="ml-auto" onclick={() => person.endSession()}>Sign out</Button>
								{/if}
							</div>
						{:else if person.signedOut}
							<a class="link px-2.5 py-1.5 text-[12.5px]" href={to(`/login?next=${encodeURIComponent(path + page.url.search)}`)}>Sign in</a>
						{/if}
					{/snippet}
				</Sidebar>
			{/snippet}
		</AppNav>
		<div class="flex min-w-0 flex-1 flex-col">
			{#if statusPage || person.bootstrap}
				{@render children()}
			{:else if person.failure}
				<div class="grid flex-1 place-items-center p-8">
					<div class="max-w-md text-center">
						<h1 class="text-[15px] font-semibold">{person.failure.title}</h1>
						<p class="text-muted-foreground mt-2 text-[13px]">{person.failure.detail}</p>
						{#if !person.failure.configuration}<Button class="mt-4" onclick={() => location.reload()}>Retry</Button>{/if}
					</div>
				</div>
			{:else}
				<div class="grid flex-1 place-items-center"><div class="w-60"><Loading /></div></div>
			{/if}
		</div>
	</div>
{/if}
