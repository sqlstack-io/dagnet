// How the run page words a DagNet run: its log's lines, and the small hosts its tree, panels and menu take.
import { visibleInterval } from '@sqlstack/dagnet-ui/document-activity';
import type { DetailsDrawerHost, DetailsProvenance } from '@sqlstack/dagnet-ui/run-drawers/details-drawer';
import type { JobDrawerHost } from '@sqlstack/dagnet-ui/run-drawers/job-drawer';
import type { NodeDrawerHost } from '@sqlstack/dagnet-ui/run-drawers/node-drawer';
import type { NodeMenuHost } from '@sqlstack/dagnet-ui/run-menus/node-menu';
import { runLog, secsText, type LogLine, type RunLogHost } from '@sqlstack/dagnet-ui/run-pane/log';
import { preparing, type StepNames } from '@sqlstack/dagnet-ui/run-tree/preparing';
import type { LogTabHost } from '@sqlstack/dagnet-ui/run-pane/log-tab';
import type { RunTreeViewHost } from '@sqlstack/dagnet-ui/run-tree/run-tree-view';
import { nodeStatusLabel, nodeStatusTone } from '@sqlstack/dagnet-ui/node-status';
import { shortRunId } from '@sqlstack/dagnet-ui/run-id';
import type { Run, RunEventLevel, RunEventPhase, RunNode } from '@sqlstack/dagnet-ui/runs';
import type { Resource } from '@sqlstack/ui-kit/list/resource';
import { to } from '$lib/app';
import { place } from '$lib/place.svelte';
import type { DagEvent } from '$lib/run-page';

export type DagLine = LogLine<RunNode>;

/** The standalone CLI prints its failure summary to Output, separate from the node status. */
export function failureOutput(nodes: readonly Pick<RunNode, 'runId' | 'nodeKey' | 'status'>[], logs: readonly { id: string; output: readonly { text: string; stream: string }[] }[]) {
	const excerpts = new Map<string, { nodeKey: string; prefix: string; message: string }>();
	const failed = new Set(nodes.filter(n => n.status === 'failed').map(n => `${n.runId}/${n.nodeKey}`));
	if (!failed.size) return excerpts;
	for (const { id, output } of logs) {
		for (const { text, stream } of output) {
			// The CLI ends its report with a command summary, even for an asset named Build.
			if (text === 'Build failed: Python assets failed.' || text === 'Build failed: Python checks failed.') continue;
			const match = /^(\S+) (fail|failed:) (.+)$/.exec(text);
			if (!match) continue;
			const check = match[2] === 'fail';
			const key = `${check ? 'check' : 'asset'}:${match[1]}`;
			if (stream === (check ? 'stdout' : 'stderr') && failed.has(`${id}/${key}`)) excerpts.set(`${id}/${key}`, { nodeKey: key, prefix: `${match[1]} ${match[2]}`, message: match[3] });
		}
	}
	return excerpts;
}

/** Quote only the complete refusal for the failed retry in this attempt. */
export function retryRefusals(attempts: readonly Pick<Run, 'id' | 'status' | 'parentRunId' | 'rerunOfRunId'>[], nodes: readonly Pick<RunNode, 'runId' | 'nodeKey' | 'status'>[], logs: readonly { id: string; output: readonly { text: string; stream: string }[] }[]) {
	const retries = new Set(attempts.filter(r => r.status === 'failed' && r.parentRunId && r.rerunOfRunId).map(r => r.id));
	const excerpts = new Map<string, { nodeKey: string; prefix: string; message: string }>();
	if (!retries.size) return excerpts;
	for (const [key, line] of failureOutput(nodes, logs)) {
		const id = key.split('/')[0];
		if (retries.has(id) && /^The group retry cannot read its rebuilt result for '[^'\r\n]+'\. Start a new group run to rebuild the missing input\.$/.test(line.message)) excerpts.set(id, line);
	}
	return excerpts;
}

/** The app's clock, which the page and its panels read. */
export const clock = $state({ now: Date.now() });
if (typeof window !== 'undefined') visibleInterval(() => (clock.now = Date.now()), 1000);

const levelOf = (e: DagEvent): RunEventLevel => (e.type.endsWith('_failed') || e.outcome === 'failed' ? 'error' : e.type.endsWith('_warned') ? 'warn' : 'info');
const toneOf: Record<RunEventLevel, string> = {
	debug: 'var(--sb-text-faint)',
	info: 'var(--sb-text-faint)',
	warn: 'var(--sb-warning)',
	error: 'var(--sb-error)'
};

/** The run process's preparation steps before its first node: each one's short name, past tense and name while under way. */
const STEP_NAMES: Record<string, StepNames> = {
	fetched: ['fetch snapshot', 'fetched snapshot', 'fetching snapshot'],
	prepared_environment: ['prepare environment', 'prepared environment', 'preparing environment'],
	planned: ['plan', 'planned', 'planning']
};

/** A finished step in one line, such as `Fetched snapshot · 0.4s`. */
function stepSummary(p: RunEventPhase): string {
	const done = STEP_NAMES[p.phase]?.[1] ?? p.phase.replaceAll('_', ' ');
	return `${done[0].toUpperCase()}${done.slice(1)}${p.durationMs === null ? '' : ` · ${secsText(p.durationMs)}`}`;
}

const prepared = preparing({ stepNames: STEP_NAMES, phaseSummary: stepSummary });
/** A run process can finish before any node starts, for example when its input is missing. */
const processEvents = (events: readonly DagEvent[]) => events.map((e) => {
	if (e.type === 'run_started') return { ...e, type: 'launched' };
	if (e.type === 'run_finished') return { ...e, type: 'terminated' };
	return e;
});

/** The run page's Preparing line, from the steps the run process reported. */
export const PREPARATION = {
	preparation: (events: readonly DagEvent[], runId: string, nodes: readonly RunNode[]) => prepared.preparation(processEvents(events), runId, nodes),
	preparations: (events: readonly DagEvent[], nodes: readonly RunNode[], runs: ReadonlySet<string>) => prepared.preparations(processEvents(events), nodes, runs)
};

/** One of the run's events as a log line: its type in words, then its message. */
function lineOf(e: DagEvent): DagLine {
	const level = levelOf(e);
	const words = e.phase && e.type === 'invocation_phase' ? stepSummary(e.phase) : e.type.replace(/^run_/, 'run ').replaceAll('_', ' ');
	return {
		id: e.id,
		runId: e.runId,
		at: e.occurredAt,
		nodeKey: e.nodeKey,
		level,
		category: e.nodeKey ? 'nodes' : 'run',
		text: e.message ? `${words}: ${e.message}` : words,
		title: `${e.type}${e.producer ? ` (${e.producer})` : ''}${e.message ? `: ${e.message}` : ''}`,
		tone: toneOf[level],
		stream: null,
		pinned: false,
		...(e.outcome ? { outcome: e.outcome } : {})
	};
}

/** How a node ended, in words that start with its mark, as the Log tab draws them. */
function outcomeWords(n: RunNode, said: string | null, skip: string | null): string {
	const took = n.startedAt && n.endedAt ? secsText(Date.parse(n.endedAt) - Date.parse(n.startedAt)) : null;
	const join = (parts: (string | null)[]) => parts.filter(Boolean).join(' · ');
	switch (n.status) {
		case 'success':
		case 'warn':
			return join([`${n.status === 'warn' ? '⚠' : '✓'} ${n.kind === 'check' ? 'passed' : 'built'}`, took]);
		case 'failed':
			return join([`✗ failed ${[n.errorCode && `[${n.errorCode}]`, n.errorMessage ?? said ?? 'loading error…'].filter(Boolean).join(' ')}`]);
		case 'skipped':
			return join(['⊘ skipped', skip?.replace(/^skipped: /, '') ?? null]);
		case 'running':
			return `▸ ${n.kind === 'check' ? 'checking' : 'building'}`;
		default:
			return nodeStatusLabel[n.status].toLowerCase();
	}
}

/** A node's one line: how it ended, from its events in time order. */
function nodeLine(n: RunNode, evs: readonly DagEvent[], skip: string | null, at: string): DagLine {
	const level: RunEventLevel = n.status === 'failed' ? 'error' : n.status === 'warn' ? 'warn' : 'info';
	const said = evs.findLast((e) => e.message && !e.lease)?.message ?? null;
	const allocation = evs.findLast((e) => e.lease);
	const units = allocation && evs.filter((e) => e.type === allocation.type && e.lease).map((e) => e.lease).join('; ');
	const action = allocation?.type === 'node_resource_expired' ? 'Expired' : allocation?.type === 'node_resource_released' ? 'Released' : 'Leased';
	const result = n.status === 'success' ? evs.findLast((e) => e.result)?.result : undefined;
	const reused = result?.outcome === 'reused' && result.source_run_id;
	const outcome = reused ? `✓ reused from run ${shortRunId(reused)} · ${result.reuse_reason === 'job' ? 'job setting' : '--reuse'}` : outcomeWords(n, said, skip);
	const details: [string, string][] = [];
	if (n.status === 'failed' && n.errorMessage) details.push(['Cause', n.errorMessage]);
	if (result?.source_run_id) {
		details.push(['Source run', result.source_run_id], ['Version', [result.version, result.committed_at].filter(Boolean).join(' · ')]);
		for (const [input, raw] of Object.entries(result.inputs ?? {})) {
			const read = raw as { source_run_id?: string; input_version?: string; evidence_json?: { committed_at?: string } };
			details.push([`Input ${input}`, [read.source_run_id ? `Run ${read.source_run_id}` : 'Unknown run', read.input_version, read.evidence_json?.committed_at].filter(Boolean).join(' · ')]);
		}
	}
	return {
		id: `node-${n.runId}-${n.nodeKey}`,
		runId: n.runId,
		at,
		nodeKey: n.nodeKey,
		level,
		category: 'nodes',
		text: units ? `${outcome} · ${action}: ${units}` : outcome,
		title: evs.map((e) => `${e.type}${e.message ? `: ${e.message}` : ''}`).join('\n'),
		tone: nodeStatusTone[n.status],
		stream: null,
		pinned: false,
		tag: { text: nodeStatusLabel[n.status].toLowerCase(), tone: nodeStatusTone[n.status], repeats: true },
		node: n,
		details: details.length ? details : undefined,
		long: n.errorDetail && n.errorDetail !== n.errorMessage ? n.errorDetail : undefined,
		code: n.errorCode
	};
}

const LOG: RunLogHost<DagEvent, RunNode, DagLine, 'build'> = {
	work: 'build',
	printed: {},
	lineOf,
	nodeLine: (n, evs, skip, at) => nodeLine(n, evs, skip, at),
	// DagNet's events report no steps of their own.
	stepOf: () => undefined,
	stepFailed: () => false,
	covers: () => null
};

export const { logParts } = runLog(LOG);

const outputHref = (runId: string, nodeKey: string) => `/runs/${runId}/output/${encodeURIComponent(nodeKey)}`;

export const LOG_TAB: LogTabHost<DagLine> = {
	to,
	clock,
	outputHref: (runId, nodeKey) => to(outputHref(runId, nodeKey)),
	// As SQLBuild names them: a node's outcome, the run's own events, and printed output.
	kindOf: (e) => (e.category === 'nodes' ? 'node' : e.category === 'output' ? 'output' : 'run'),
	outcomeOf: (e) => e.node?.status ?? e.outcome ?? null,
	outcomes: ['success', 'failed', 'skipped', 'running'],
	kindsHint: 'node, run, output',
	outcomesHint: 'success, failed, skipped, running; a,b for either',
	quick: [],
	states: {
		failed: 'outcome:failed',
		built: 'outcome:success',
		skipped: 'outcome:skipped',
		running: 'outcome:running'
	},
	plainLong: () => true,
	keys: { node: 'dagnet.log.node', job: 'dagnet.log.job' }
};

export const TREE_VIEW: RunTreeViewHost<RunNode> = {
	to,
	did: () => null,
	soFar: () => null,
	nameKey: 'dagnet.run.treeName'
};

export const NODE_DRAWER: NodeDrawerHost<RunNode> = {
	to,
	now: () => clock.now,
	did: () => null,
	outputHref: (runId, nodeKey) => to(outputHref(runId, nodeKey))
};

export const NODE_MENU: NodeMenuHost<Run> = {
	off: false,
	can: (permission) => place.can(permission),
	newestVersion: () => null,
	// dgn server reruns named nodes of a job's or an ad-hoc run; a group run reruns whole, from the header.
	rerunsByNode: (run) => run.kind !== 'job_group',
	carriedFlags: () => [],
	words: {
		restart: 'Unfinished nodes will rerun. DagNet will ask before rebuilding inputs on a newer version.',
		cancels: 'Cancels the job.',
		unwaited: 'Stops its run process now, without waiting for its steps to stop.'
	}
};

export function jobDrawer(recentRuns: (jobKey: () => string, limit: number) => Resource<Run[]>): JobDrawerHost<Run> {
	return {
		to,
		now: () => clock.now,
		canCancel: () => false,
		recentRuns,
		jobsAfter: async () => []
	};
}

export const DETAILS_DRAWER: DetailsDrawerHost<DetailsProvenance> = {
	to,
	now: () => clock.now,
	units: (command) => command.split(/\s+/).filter(Boolean),
	binary: 'dgn',
	version: () => '',
	withheld: 'Hidden: reading variable values needs view on the job',
	queueTitle: 'Queue'
};
