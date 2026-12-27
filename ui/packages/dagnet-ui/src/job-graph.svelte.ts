import type { JobGroupMember } from './group-waits';
import type { SelectedMember } from './job-detail';
import { createDetailsPanel } from './lineage/details-panel.svelte';
import { notWaitedLinks, waitReasons, type waitLinks, type MemberInfo, type MemberSelection } from './lineage/member-graph';

/** The selection bar narrows the graph. Graph clicks only change the details rail. */
export function createJobGraph(
	job: () => { kind: string; groupMembers?: JobGroupMember[] | null } | null | undefined,
	infoOf: () => Map<string, MemberInfo> | null | undefined,
	links: () => ReturnType<typeof waitLinks>,
	selectedKeys: () => ReadonlySet<string> | null
) {
	/** A group's members holding a selected node, each with only those nodes. */
	const shownMembers = $derived.by(() => {
		const all = job()?.groupMembers ?? [];
		const keys = selectedKeys();
		const jobs = infoOf();
		if (!keys || !jobs) return { members: all, info: jobs ?? new Map<string, MemberInfo>() };
		const info = new Map<string, MemberInfo>();
		for (const [key, job] of jobs) {
			const nodes = job.nodes?.filter((node) => keys.has(node)) ?? null;
			info.set(key, { ...job, nodes, nodeCount: nodes?.length ?? job.nodeCount });
		}
		return { members: all.filter((m) => (info.get(m.jobKey)?.nodes?.length ?? 0) > 0), info };
	});
	// Nodes clicked in the graph, by catalog key, for the details panel; what runs is the selection bar's.
	let picked = $state<string[]>([]);
	// On a group's graph: the member job, or one of its nodes, selected.
	let memberSelection = $state<MemberSelection | null>(null);
	$effect(() => {
		if (job()?.kind === 'job_group') picked = memberSelection?.node ? [memberSelection.node] : [];
	});
	// A group's sidebar works as Lineage's: closed until something is selected, then as the person last left it.
	const details = createDetailsPanel('job-group', () => !!memberSelection);
	const railOpen = $derived(job()?.kind !== 'job_group' || details.open);
	const selectedMember = $derived(memberSelection && !memberSelection.node ? memberSelection.member : null);
	const memberDef = $derived(job()?.groupMembers?.find((m) => m.jobKey === selectedMember) ?? null);
	const memberNotWaited = $derived(
		memberDef ? (memberDef.notWaitedFor ?? []).map((upstream) => ({ upstream, reasons: (notWaitedLinks([memberDef]).get(`${upstream}>${memberDef.jobKey}`) ?? []).slice(0, 5) })) : []
	);
	/** The member job selected on the graph, as the side panel shows it. */
	const member = $derived.by((): SelectedMember | null => {
		if (!selectedMember) return null;
		const facts = infoOf()?.get(selectedMember) ?? null;
		const members = job()?.groupMembers;
		return {
			key: selectedMember,
			nodeCount: facts?.nodeCount,
			description: facts?.description,
			lastRun: facts?.lastRun,
			waits: members ? waitReasons(selectedMember, members, links()) : [],
			notWaited: memberNotWaited,
			startBy: memberDef?.startBy ?? null,
			notBefore: memberDef?.notBefore ?? null
		};
	});
	return {
		details,
		get shownMembers() { return shownMembers; },
		get railOpen() { return railOpen; },
		get member() { return member; },
		get picked() { return picked; },
		set picked(keys: string[]) { picked = keys; },
		get selection() { return memberSelection; },
		set selection(value: MemberSelection | null) { memberSelection = value; }
	};
}
