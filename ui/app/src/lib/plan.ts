// What the Plan page reads of `dgn server`: the one command it takes, a run of a published job narrowed by
// selectors (`dgn build --select job:<name>,<selector>`), its dry run and plan, which are the server's answer to
// that run request, its launch, and what the command line suggests.
import { ApiError } from '@sqlstack/dagnet-ui/api-errors';
import { commandGrammar, commandJob as namedCommand, shellQuote, type CommandParts, type VerbSpec } from '@sqlstack/dagnet-ui/command';
import { commandAssist, type AssistData } from '@sqlstack/dagnet-ui/command-assist';
import type { PageJob, PagePlan, PlanAnswer, PlanCheck, PlanPageClient } from '@sqlstack/dagnet-ui/plan-page/host';
import { refusalReader } from '@sqlstack/dagnet-ui/refusal';
import type { components } from '@sqlstack/dagnet-ui/schema';
import { selectorSuggestions } from '@sqlstack/dagnet-ui/selector-suggest';
import { jobDefinitions, readJob } from '$lib/jobs';
import { selectionPath } from '$lib/snapshots';
import { place } from '$lib/place.svelte';
import { post } from '$lib/run-page';
import { read } from '$lib/runs';

type Wire = components['schemas'];
type Scope = { locationId: string };
export type Verb = 'build';
export type Action = Wire['Action'];
/** The vocabulary lists the command line takes values from. */
export type PlanList = 'tags' | 'kinds';

/** What the server would run: the nodes, the generation of the snapshot it starts on, and the waiting run it would join. */
export type DagPlan = PagePlan & Pick<Wire['JobPlanResponse'], 'inputs' | 'reuse'> & { job: string; selection: string[]; snapshotId: string; generation: number | null; joins: string | null; resources: Record<string, string> };

function requestLabel(request: unknown): string {
	const labels: Record<string, string> = { cpu: 'CPU', memory: 'Memory', gpu: 'GPU', gpu_memory: 'GPU memory' };
	return Object.entries(request as Record<string, unknown>).flatMap(([name, amount]) => {
		if (name === 'extra' || name === 'selector') {
			return Object.entries(amount as Record<string, number | string[]>).map(([key, value]) =>
				`${key}: ${Array.isArray(value) ? value.join(' or ') : value}`
			);
		}
		return `${labels[name] ?? name}: ${amount}`;
	}).join(' · ');
}

export const BINARY = 'dgn';

const selector = (flag: string, dest: string, aliases: string[], description: string) => ({ flag, dest, aliases, type: 'selector' as const, choices: null, repeatable: true, requires: null, description });

/** `dgn build` as the web runs it: a published job, narrowed by selectors, on the location's newest snapshot. */
export const VERBS: VerbSpec<Verb, Action>[] = [
	{
		name: 'build',
		description: 'Run a published job, or part of it',
		flags: [selector('--select', 'select', ['-s'], 'The job to run, job:<name>, and what to build within it after a comma'), selector('--exclude', 'exclude', [], 'Nodes to leave out'),
			{ flag: '--reuse', dest: 'reuse', aliases: [], type: 'bool', choices: null, repeatable: false, requires: null, description: 'Reuse matching results for assets that allow it' }],
		refused: []
	}
];

export const grammar = commandGrammar<Verb, Action>(BINARY, VERBS);

export function commandJob(parts: CommandParts<Verb>) {
	const { '--reuse': reuse, ...flags } = parts.flags;
	if (reuse !== true) return namedCommand(parts);
	const job = namedCommand({ ...parts, flags });
	return job && { ...job, narrowing: { ...job.narrowing, flags: parts.flags } };
}

/** The selector types the command line suggests: the selection bar's, with the published jobs as `job:` values. */
const SELECTORS = selectorSuggestions<PlanList | 'jobs'>([
	{ type: 'job', hint: 'the job to run; narrow it after a comma', values: { list: 'jobs', group: 'Jobs' } },
	{ type: 'tag', hint: 'nodes with a tag', values: { list: 'tags', group: 'Tags' } },
	{ type: 'kind', hint: 'every node of one kind: asset, check, sink', values: { list: 'kinds', group: 'Kinds' } },
	{ type: 'asset', hint: 'an asset, by name' },
	{ type: 'check', hint: 'a check, by name' },
	{ type: 'sink', hint: 'a sink, by name' }
]);
export const VALUES_OF = SELECTORS.VALUES_OF;

export const { assist, refusedRange } = commandAssist<Verb, Action, PlanList | 'jobs', AssistData<PlanList | 'jobs', Action>>({
	binary: BINARY,
	verbs: VERBS,
	verbSpec: grammar.verbSpec,
	flagSpec: grammar.flagSpec,
	parseCommand: grammar.parseCommand,
	commandJob,
	selectorOf: (key) => key,
	suggest: (typed, vocabulary, names) => SELECTORS.suggest(typed, vocabulary, names),
	valuesOf: SELECTORS.VALUES_OF,
	takesSelector: () => true,
	listedKinds: [],
	withheld: '',
	variables: { projectFile: 'dagnet_project.toml', hiddenTitle: '', readUndeclared: '', readers: () => [] },
	valueFlags: []
});

export const refusalOf = refusalReader(BINARY);

/** The command a narrowed run of `job` is, as the page's links open it. */
export function jobCommand(job: string, select: string[] = [], exclude: string[] = []): string {
	const parts: CommandParts<Verb> = { verb: 'build', select: select.length ? select.map((s) => `job:${job},${s}`) : [`job:${job}`], exclude, flags: {} };
	return grammar.buildCommand(parts);
}

/** The Plan page's address for a command, or for a selection the person picked elsewhere, which names no job yet. */
export function planHref(selection: { select: string; exclude: string }): string {
	const words = (text: string) => text.trim().split(/\s+/).filter(Boolean);
	const parts: CommandParts<Verb> = { verb: 'build', select: words(selection.select), exclude: words(selection.exclude), flags: {} };
	return `/plan?cmd=${encodeURIComponent(grammar.buildCommand(parts))}`;
}

const targetOf = (scope: Scope) => (place.scope?.locationId === scope.locationId ? place.scope.target : '');

/** The command's run request, or why the command isn't one. */
type PlannedJob = { job: string; select: string[]; exclude: string[]; reuse?: boolean };
function requestOf(command: string[]): PlannedJob | { problem: string; parts: CommandParts<Verb> } {
	const parts = grammar.parseCommand([BINARY, ...command].map(shellQuote).join(' '));
	const flag = Object.keys(parts.flags).find((name) => name !== '--reuse' || parts.flags[name] !== true);
	if (flag) return { problem: `${BINARY} build takes --select, --exclude and --reuse here. Check ${flag}.`, parts };
	if (parts.vars?.length) return { problem: `${BINARY} build takes no --vars here`, parts };
	const named = commandJob(parts);
	if (!named) return { problem: '', parts };
	return { job: named.job, select: named.narrowing.select, exclude: named.narrowing.exclude, reuse: parts.flags['--reuse'] === true || undefined };
}

/** A published job as the page names it: its key, whether it is a group, and the nodes it selects. */
export type PlanJob = { key: string; group: boolean; nodes: string[] };

/** The location's published jobs and groups, which `job:` takes. */
export async function listPlanJobs(scope: Scope): Promise<PlanJob[]> {
	const jobs = await jobDefinitions({ locationId: scope.locationId, target: targetOf(scope) });
	return jobs.filter((j) => !place.snapshot || j.kind !== 'job_group').map((j) => ({ key: j.job_key, group: j.kind === 'job_group', nodes: j.selection }));
}

/** Why a selection with no job can't run, naming the published jobs that hold all of it. */
function noJobProblem(selection: string[], jobs: PlanJob[] | null): string {
	const holding = jobs ? jobs.filter((j) => selection.length && selection.every((key) => j.nodes.includes(key))).map((j) => `job:${j.key}`) : [];
	const lead = 'A run builds within one published job: add job:<name> to --select, and narrow it after a comma';
	return holding.length ? `${lead}. ${holding.length === 1 ? 'This job holds' : 'These jobs hold'} the whole selection: ${holding.slice(0, 3).join(', ')}` : `${lead}.`;
}

/** A waiting run can leave the queue even while the snapshot stays the same. */
function planned(scope: Scope, run: PlannedJob): Promise<Wire['JobPlanResponse']> {
	const body = { run_id: crypto.randomUUID(), location_id: scope.locationId, target: targetOf(scope), snapshot: place.snapshot?.name, job_key: run.job, reason: 'Plan page', priority: 0, select: run.select, exclude: run.exclude, reuse: run.reuse };
	return post<Wire['JobPlanResponse']>('/runs/plan', body);
}

/** The server's refusal as one line. */
function errorText(error: unknown): string {
	if (!(error instanceof Error)) return String(error);
	try {
		return (JSON.parse(error.message) as { error?: string }).error ?? error.message;
	} catch {
		return error.message;
	}
}

/** The Plan page's server calls. A plan is the server's answer to the run request, so nothing is paged or cancelled. */
export function planClient(jobs: () => PlanJob[] | null): PlanPageClient<Verb, Action, DagPlan, never, PageJob, never> {
	return {
		async checkAdhocRun(scope, request): Promise<PlanCheck<Verb, Action>> {
			const permissions = [{ action: 'job.run' as const, allowed: place.can('job.run'), reason: place.can('job.run') ? null : 'Requires job.run' }];
			const check = (selection: string[], error: string | null): PlanCheck<Verb, Action> => ({ verb: 'build', selection, writeSet: selection, settings: {}, variables: [], permissions, error, errorLocation: null, launchable: !error && permissions[0].allowed, stillRunning: [] });
			const run = requestOf(request.command);
			if ('problem' in run) {
				if (run.problem || !run.parts.select.length) return check([], run.problem || noJobProblem([], jobs()));
				// A selection with no job yet: what it selects, and the jobs that could run it.
				const query = new URLSearchParams({ limit: '1000', select: run.parts.select.join(' ') });
				if (run.parts.exclude.length) query.set('exclude', run.parts.exclude.join(' '));
				const picked = await read<Wire['SelectionEvaluation']>(`${selectionPath({ locationId: scope.locationId, target: targetOf(scope) })}?${query}`);
				return check(picked.keys, picked.error ? picked.error.message : noJobProblem(picked.keys, jobs()));
			}
			try {
				return check((await planned(scope, run)).selection, null);
			} catch (error) {
				if (error instanceof ApiError && error.status < 500) return check([], errorText(error));
				throw error;
			}
		},
		async planBuild(scope, command): Promise<PlanAnswer<DagPlan>> {
			const run = requestOf(command);
			if ('problem' in run) return { plan: null, error: run.problem || noJobProblem([], jobs()) };
			try {
				const answer = await planned(scope, run);
				const unplaceable = new Set(answer.unplaceable);
				const resources = Object.fromEntries(Object.entries(answer.resources ?? {}).map(([key, request]) => {
					let label = requestLabel(request);
					if (unplaceable.has(key)) {
						const reason = answer.unplaceable_reasons?.[key];
						if (reason) return [key, `${label}\n${reason}`];
						label += '\nNo single worker can meet this request.';
						const gpu = (request as { gpu?: number }).gpu;
						if (gpu && !Number.isInteger(gpu)) label += ' Fractional GPUs require sharing. If a worker has a GPU that cannot be shared, request gpu=1.';
					}
					return [key, label];
				}));
				const unsupported = Object.entries(answer.resources ?? {}).some(([key, request]) => unplaceable.has(key) && (Object.hasOwn(request as object, 'gpu') || Object.hasOwn(request as object, 'extra')));
				const conflict = Object.entries(answer.unplaceable_reasons ?? {}).find(([key]) => key.startsWith('job:'));
				const blockedReason = conflict?.[1] ?? (unsupported ? 'No worker can meet the device request. Check sandbox worker capacity or exclude the affected steps.' : undefined);
				return { plan: { job: run.job, selection: answer.selection, snapshotId: answer.snapshot_id, generation: answer.generation ?? null, joins: answer.joins ?? null, resources, inputs: answer.inputs ?? {}, reuse: answer.reuse ?? {}, blockedReason }, error: null };
			} catch (error) {
				return { plan: null, error: errorText(error) };
			}
		},
		planRows: () => Promise.reject(new Error('A DagNet plan has no pages')),
		cancelPlan: async () => {},
		leavePlan: () => {},
		async getJob(scope, key): Promise<PageJob | null> {
			const job = await readJob({ locationId: scope.locationId, target: targetOf(scope) }, key);
			return job && { key: job.key, cursorType: null, groupMembers: null };
		},
		launchAdhocRun: () => Promise.reject(new Error('A run builds within one published job: add job:<name> to --select')),
		launchJob(scope, key, options = {}) {
			return post<Wire['JobRunResponse']>('/runs', {
				run_id: options.runId ?? crypto.randomUUID(),
				location_id: scope.locationId,
				target: targetOf(scope),
				snapshot: place.snapshot?.name,
				job_key: key,
				reason: 'Started from the Plan page',
				priority: 0,
				reuse: options.reuse,
				select: options.select ?? [],
				exclude: options.exclude ?? []
			});
		},
		launchJobFromScratch: () => Promise.reject(new Error('DagNet has no rebuild from nothing'))
	};
}
