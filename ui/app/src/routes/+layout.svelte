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
	import HardDriveIcon from '@lucide/svelte/icons/hard-drive';
	import PlayIcon from '@lucide/svelte/icons/play';
	import PuzzleIcon from '@lucide/svelte/icons/puzzle';
	import ScrollTextIcon from '@lucide/svelte/icons/scroll-text';
	import ShieldIcon from '@lucide/svelte/icons/shield';
	import SquareTerminalIcon from '@lucide/svelte/icons/square-terminal';
	import UsersIcon from '@lucide/svelte/icons/users';
	import WrenchIcon from '@lucide/svelte/icons/wrench';
	import { useLayoutWorker } from '@sqlstack/dagnet-ui/lineage/graph-flow.svelte';
	import AccountLine from '@sqlstack/dagnet-ui/shell/account-line.svelte';
	import ProductMark from '@sqlstack/dagnet-ui/shell/product-mark.svelte';
	import ScopeSwitcher, { type Scope } from '@sqlstack/dagnet-ui/shell/scope-switcher.svelte';
	import { setGraphHost } from '@sqlstack/dagnet-ui/lineage/graph-host';
	import LayoutWorker from '@sqlstack/dagnet-ui/lineage/layout.worker?worker';
	import { VOCABULARY } from '$lib/catalog';
	import { problemSummary, setLowCalendars } from '$lib/health';
	import { useNow } from '$lib/now.svelte';
	import { startSelection } from '$lib/selection';
	import { createResource } from '$lib/resource.svelte';
	import { appPath, health, healthReads, PRODUCT, to } from '$lib/app';
	import { person } from '$lib/person.svelte';
	import { place } from '$lib/place.svelte';
	import { listNames } from '$lib/snapshots';

	let { children } = $props();

	/** The running DagNet release, as SQLBuild's sidebar shows its own. */
	const toolVersion = $derived(person.bootstrap ? { text: `v${person.bootstrap.version}`, title: `${PRODUCT} ${person.bootstrap.version} · server` } : null);
	/** A location target as the switcher lists it; `dgn server` serves one target per location. */
	const scopeOf = (choice: { location_id: string; name: string; target: string }): Scope => ({ id: choice.location_id, name: choice.name, detail: choice.target });

	// What every page's graphs and selection bar read of the app.
	const now = useNow();
	const names = createResource(listNames, ['snapshot'], { everyMs: 30_000 });
	const snapshot = $derived(place.snapshot);
	$effect(() => {
		if (person.signedOut) place.snapshot = null;
		if (!snapshot || !names.data) return;
		const active = names.data.snapshots.find(s => s.name === snapshot.name && s.generation != null);
		if (active?.snapshot_id !== snapshot.snapshot_id) place.snapshot = active ?? null;
	});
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
				...(place.can('user.manage') ? [{ label: 'Artifact Store', href: '/artifact-store', icon: HardDriveIcon }] : []),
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
				...(place.can('audit.view') ? [{ label: 'Audit Log', href: '/settings/audit', icon: ScrollTextIcon }] : [])
			]
		}
	]);
	type Counts = { openProblems: number };
	/** The server's open problems, the badge on Locations. */
	const problems = createResource(() => person.bootstrap ? problemSummary() : Promise.resolve(null), ['location_health', 'ticks', 'runs', 'triggers', 'snapshot'], { serverWide: true, everyMs: 30_000 });
	const counts = $derived<Counts | null>(problems.data ? { openProblems: problems.data.count } : null);
	setLowCalendars(() => person.bootstrap && !problems.error ? problems.data?.calendars ?? [] : []);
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
				<Sidebar groups={person.bootstrap ? NAV : []} {path} {to} {counts} blocked={false} problemsTone="var(--sb-warning)" showGeneral={true} showStatus>
					{#snippet header()}
						<ProductMark product={PRODUCT} logo={{ light: logoForLight, dark: logoForDark }} version={toolVersion} />
						{#if place.current}
							<ScopeSwitcher current={scopeOf(place.current)} choices={place.choices.map(scopeOf)} onchoose={(id) => place.choose(id)}
								onlocations={() => goto(to('/locations'))} snapshots={names.data} snapshotError={names.error} selected={snapshot?.name} now={now.value}
								onpick={(name) => { place.snapshot = name === 'default' ? null : names.data?.snapshots.find(s => s.name === name && s.generation != null) ?? null; navDrawer.open = false; }} />
						{/if}
					{/snippet}
					{#snippet account()}
						{#if person.bootstrap}
							<AccountLine
								name={person.bootstrap.display_name ?? person.bootstrap.access.name}
								signOut={person.signOut?.kind === 'link' ? { href: person.signOut.href } : person.signOut?.kind === 'session' ? { end: () => person.endSession() } : null}
							/>
						{:else if person.signedOut}
							<a class="link px-2.5 py-1.5 text-[12.5px]" href={to(`/login?next=${encodeURIComponent(path + page.url.search)}`)}>Sign in</a>
						{/if}
					{/snippet}
				</Sidebar>
			{/snippet}
		</AppNav>
		<div class="flex min-w-0 flex-1 flex-col">
			{#if statusPage || person.bootstrap}
				{#if snapshot}
					<div class="bg-primary/10 text-primary flex items-center gap-2 px-4 py-1 text-xs">
						<GitBranchIcon size={14} /><span class="min-w-0 truncate"><code>{snapshot.name}</code> · v{snapshot.generation} · {snapshot.branch ? `branch ${snapshot.branch}` : 'No branch'}{snapshot.commit ? ` · ${snapshot.commit.slice(0, 8)}` : ''}{snapshot.dirty ? ' · uncommitted changes' : ''}</span>
						<Button variant="accent" size="bar" class="ml-auto border-current" onclick={() => (place.snapshot = null)}>Back to default</Button>
					</div>
				{/if}
				{#key snapshot?.snapshot_id}{@render children()}{/key}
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
