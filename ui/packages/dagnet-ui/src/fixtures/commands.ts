// A neutral command table for testing the shared command line: a `dgn` with a build verb that takes a job run's
// options and a test verb that doesn't, and its suggestions with no flags of the app's own. Pure.

import { commandAssist, type AssistData } from '../command-assist';
import { commandGrammar, commandJob, type FlagSpec, type FlagType, type VerbSpec } from '../command';
import { selectorSuggestions } from '../selector-suggest';

export type Verb = 'build' | 'test';
export const BINARY = 'dgn';

const flag = (name: string, type: FlagType, more: Partial<FlagSpec> = {}): FlagSpec => ({ flag: name, dest: name.slice(2).replaceAll('-', '_'), aliases: [], type, choices: null, repeatable: false, requires: null, description: name, ...more });
const select = flag('--select', 'selector', { aliases: ['-s'], repeatable: true });
const exclude = flag('--exclude', 'selector', { repeatable: true });
const vars = flag('--vars', 'string', { repeatable: true, requires: 'run.vars' });
const verbose = flag('--verbose', 'bool', { aliases: ['-v'] });
const cursors = ['--start-cursor', '--end-cursor'].flatMap((bound) => [flag(bound, 'string'), flag(`${bound}-ts`, 'timestamp'), flag(`${bound}-int`, 'int')]);

export const VERBS: VerbSpec<Verb>[] = [
	{
		name: 'build',
		description: 'Build assets',
		flags: [select, exclude, vars, verbose, flag('--full-refresh', 'bool'), flag('--changed', 'attached'), flag('--reach', 'string', { choices: ['job', 'all'] }), flag('--concurrency', 'int'), ...cursors],
		refused: []
	},
	{ name: 'test', description: 'Run checks', flags: [select, exclude, vars, verbose], refused: [] }
];

export const grammar = commandGrammar<Verb>(BINARY, VERBS);

const SELECTORS = selectorSuggestions<'tags' | 'jobs' | 'jobGroups' | 'kinds'>([
	{ type: 'tag', hint: 'nodes with a tag', values: { list: 'tags', group: 'Tags' } },
	{ type: 'job', hint: 'everything a job selects', values: { list: 'jobs', group: 'Jobs' } },
	{ type: 'job_group', hint: "everything a job group's jobs select", values: { list: 'jobGroups', group: 'Job groups' } },
	{ type: 'kind', hint: 'every node of one kind', values: { list: 'kinds', group: 'Kinds' } }
]);

/** What a value reads as when the person may not see it. */
export const WITHHELD = '[REDACTED]';

/** The command line's suggestions for this table, with no flags of the app's own. */
export const { assist, refusedRange } = commandAssist<Verb, string, 'tags' | 'jobs' | 'jobGroups' | 'kinds', AssistData<'tags' | 'jobs' | 'jobGroups' | 'kinds', string>>({
	binary: BINARY,
	verbs: VERBS,
	verbSpec: grammar.verbSpec,
	flagSpec: grammar.flagSpec,
	parseCommand: grammar.parseCommand,
	commandJob,
	selectorOf: (key) => key.slice(key.indexOf(':') + 1),
	suggest: SELECTORS.suggest,
	valuesOf: SELECTORS.VALUES_OF,
	takesSelector: () => true,
	listedKinds: [],
	withheld: WITHHELD,
	variables: { projectFile: 'dagnet_project.toml', hiddenTitle: 'Needs run.vars', readUndeclared: 'Read, declared nowhere.', readers: (v) => [{ label: 'Used by', text: `${v.readBy} ${v.readBy === 1 ? 'asset' : 'assets'}` }] },
	valueFlags: []
});
