import { describe, expect, it } from 'vitest';
import { changedBuildCounts, changedBuildLabel, commandJob, jobBuildTokens, jobRunProblem, mergeVars, rangeProblem, settledJobCommand, shellQuote, tokenize, windowOf } from './command';
import { grammar } from './fixtures/commands';

const { buildCommand, commandTokens, commandUnits, parseCommand, withVerb } = grammar;

describe('the command line', () => {
	it('splits a command into the words a POSIX shell passes, so it pastes unchanged between a terminal and the page', () => {
		// Each line's words as `sh -c "printf '%s\0' <line>"` passes them.
		const lines: [string, string[]][] = [
			[`build --vars '{"region": "EU"}'`, ['build', '--vars', '{"region": "EU"}']],
			[`build --vars {"region": "EU"}`, ['build', '--vars', '{region:', 'EU}']],
			[`build --vars {"region":"EU"}`, ['build', '--vars', '{region:EU}']],
			[`build --vars "{\\"day\\": 7, \\"path\\": \\"a\\\\\\\\b\\"}" orders`, ['build', '--vars', '{"day": 7, "path": "a\\\\b"}', 'orders']],
			[`build --vars 'region=eu west' --vars=day=7 --vars tags='["a", "b"]'`, ['build', '--vars', 'region=eu west', '--vars=day=7', '--vars', 'tags=["a", "b"]']],
			[`build it\\'s a\\ b '' "" "x"'y'z "a\\$b\\q"`, ['build', "it's", 'a b', '', '', 'xyz', 'a$b\\q']],
			[`build one\\\ntwo "three\\\nfour" 'five\\\nsix'\t seven`, ['build', 'onetwo', 'threefour', 'five\\\nsix', 'seven']]
		];
		for (const [line, words] of lines) expect(tokenize(line), line).toEqual(words);
		expect(commandTokens(`dgn build --vars '{"day": 7}'`)).toEqual(['build', '--vars', '{"day": 7}']);
		expect(tokenize(`build --vars '{"day": 7`), 'an unclosed quote while typing').toEqual(['build', '--vars', '{"day": 7']);
	});

	it('sends the tokens after dgn exactly as typed, for the server to resolve', () => {
		expect(commandTokens('  dgn build customers+ --exclude tag:finance   --concurrency 4 ')).toEqual(['build', 'customers+', '--exclude', 'tag:finance', '--concurrency', '4']);
	});
	it('keeps each --vars value exactly as typed and in order, so a rebuilt command passes the CLI the same words', () => {
		const typed = `dgn build --select orders --vars '{"id": 12345678901234567890}' --vars f=1.10 --vars 'note=late run' --vars=f=2`;
		expect(parseCommand(typed).vars).toEqual(['{"id": 12345678901234567890}', 'f=1.10', 'note=late run', 'f=2']);
		const rebuilt = buildCommand(parseCommand(typed));
		expect(commandTokens(rebuilt)).toEqual(['build', '--select', 'orders', '--vars', '{"id": 12345678901234567890}', '--vars', 'f=1.10', '--vars', 'note=late run', '--vars', 'f=2']);
		expect(commandJob(parseCommand('dgn build --select job:nightly --vars day=7')), 'a job run takes no variables').toBeNull();
		for (const word of ['', 'plain', 'a b', `it's`, '"q"', 'back\\slash']) expect(tokenize(shellQuote(word)), word).toEqual([word]);
		expect(tokenize('build --vars "abc\\'), 'a backslash still being typed in double quotes').toEqual(['build', '--vars', 'abc\\']);
	});
	it('merges --vars values as the CLI does: key by key, a later value winning, VALUE read as JSON when it parses', () => {
		expect(mergeVars(['{"day": 1, "region": "eu"}', 'day=7', 'note=late run', 'tags=["a"]', 'region="apac"'])).toEqual({ vars: { day: 7, region: 'apac', note: 'late run', tags: ['a'] } });
		expect(mergeVars(['[1]'])).toEqual({ error: expect.stringContaining('--vars must be a JSON object or KEY=VALUE') });
		expect(mergeVars(['{day: 1}'])).toEqual({ error: expect.stringContaining('--vars must be valid JSON') });
	});
	it('reads --changed as the CLI does: its counts only after =, never the next token', () => {
		expect(parseCommand('dgn build --changed customers').select).toEqual([]);
		expect(parseCommand('dgn build --changed customers').flags).toEqual({ '--changed': true });
		expect(parseCommand('dgn build --changed=definition,source_data --reach all').flags).toEqual({ '--changed': 'definition,source_data', '--reach': 'all' });
		expect(withVerb('dgn build --select customers --changed=source_data --reach all', 'build')).toBe('dgn build --select customers --changed=source_data --reach all ');
	});
	it('keeps the selection and only the flags the new verb accepts when switching verbs', () => {
		expect(withVerb('dgn build --select customers --full-refresh --verbose --concurrency 4', 'test')).toBe('dgn test --select customers --verbose ');
	});
	it('refuses bare selectors without turning a mixed command into a whole job', () => {
		const parts = parseCommand("dgn build orders --vars 'region=eu west' customers -s job:daily");
		expect(parts.selectionError?.text).toBe("dgn build: error: selectors need --select. Run: dgn build --select orders customers --vars 'region=eu west' -s job:daily");
		expect(commandJob(parseCommand('dgn build orders -s job:daily'))).toBeNull();
		expect(parseCommand('dgn build --select=job:daily orders').selectionError).toBeDefined();
		expect(parseCommand('dgn build -s orders customers --exclude archived').selectionError).toBeUndefined();
	});
	it('narrows a job run by intersecting every selector with the job, as dgn build would select it', () => {
		expect(jobBuildTokens('nightly', parseCommand('dgn build --exclude customers'))).toEqual(['build', '--select', 'job:nightly', '--exclude', 'customers']);
		expect(jobBuildTokens('nightly', parseCommand('dgn build --select orders +tag:finance --full-refresh'))).toEqual(['build', '--select', 'job:nightly,orders', 'job:nightly,+tag:finance', '--full-refresh']);
		expect(jobBuildTokens('daily', parseCommand('dgn build --select orders'), true)).toEqual(['build', '--select', 'job_group:daily,orders']);
	});
	it("reads the job a command runs from the command alone, and only a build within one job with a job run's options", () => {
		const job = (text: string) => commandJob(parseCommand(text));
		expect(job('dgn build --select job:nightly')).toEqual({ job: 'nightly', jobGroup: false, narrowing: parseCommand('dgn build') });
		expect(job('dgn build --select job_group:daily,orders')).toEqual({ job: 'daily', jobGroup: true, narrowing: parseCommand('dgn build --select orders') });
		expect(job('dgn build --select job:nightly,orders job:nightly,+tag:finance --exclude customers --full-refresh')).toEqual({
			job: 'nightly',
			jobGroup: false,
			narrowing: parseCommand('dgn build --select orders +tag:finance --exclude customers --full-refresh')
		});
		// The whole job named beside a narrowing is the whole job.
		expect(job('dgn build --select job:nightly job:nightly,orders')?.narrowing.select).toEqual([]);
		// A selector beyond the job, a second job, another verb or an option a job run doesn't take: an ad-hoc build.
		for (const text of ['dgn build --select job:nightly orders', 'dgn build --select job:nightly job:hourly', 'dgn build --select job_group:daily job:daily', 'dgn build --select job:nightly_extra,orders job:nightly', 'dgn test --select job:nightly', 'dgn build --select job:nightly --concurrency 4', 'dgn build --select job:nightly+', 'dgn build --select job:nightly,', 'dgn build']) {
			expect(job(text), text).toBeNull();
		}
	});
	it("refuses a job run's rebuild and date range together, and a range without both bounds", () => {
		expect(jobRunProblem(parseCommand('dgn build --select job:nightly --exclude orders --full-refresh'))).toBeNull();
		expect(jobRunProblem(parseCommand('dgn build --select job:nightly --full-refresh --start-cursor-int 1 --end-cursor-int 2'))).toMatch(/not both/);
		expect(jobRunProblem(parseCommand('dgn build --select job:nightly --start-cursor-int 1'))).toMatch(/start and an end/);
	});
	it('waits for an option being typed in a job run instead of refusing it', () => {
		// `--` and `--sel` may become --select; `--conc` can only become an option a job run refuses.
		for (const text of ['dgn build -s job:nightly --', 'dgn build -s job:nightly,orders --sel', 'dgn build -s job:nightly --full']) {
			const settled = settledJobCommand(parseCommand(text));
			expect(settled.typing).toBe(true);
			expect(jobRunProblem(settled.parts)).toBeNull();
		}
		// `--conc` can only become an option a job run doesn't take, so the command is an ad-hoc build.
		const refused = settledJobCommand(parseCommand('dgn build --select job:nightly --conc'));
		expect(refused.typing).toBe(false);
		expect(commandJob(refused.parts)).toBeNull();
		expect(settledJobCommand(parseCommand('dgn build --full-refresh')).typing).toBe(false);
		// A whole option is never the start of a longer one: plain --start-cursor isn't a half-typed --start-cursor-ts.
		const plain = settledJobCommand(parseCommand('dgn build --select job:orders_daily --start-cursor 2026-12-01 --end-cursor 2026-12-15'));
		expect(plain.typing).toBe(false);
		expect(plain.parts.flags).toEqual({ '--start-cursor': '2026-12-01', '--end-cursor': '2026-12-15' });
	});
	it("keeps a plain cursor pair a job run's window, typed by the job's cursor", () => {
		const plain = parseCommand('dgn build --select job:orders_daily --start-cursor 2026-12-01T00:00:00Z --end-cursor 2026-12-15T00:00:00Z');
		expect(commandJob(plain)?.job).toBe('orders_daily');
		expect(windowOf(plain, 'timestamp')).toEqual({ type: 'timestamp', start: '2026-12-01T00:00:00Z', end: '2026-12-15T00:00:00Z' });
		expect(jobRunProblem(plain, 'timestamp')).toBeNull();
		// A job without one cursor type gives the pair no type, so the run says which flags name it.
		expect(windowOf(plain, null)).toBeNull();
		expect(jobRunProblem(plain, null)).toMatch(/--start-cursor-ts and --end-cursor-ts, or --start-cursor-int/);
		// Mixed with a typed pair, which dgn refuses, rather than dropping the plain range.
		const mixed = parseCommand('dgn build --select job:orders_daily --start-cursor-ts 2026-12-01T00:00:00Z --end-cursor-ts 2026-12-15T00:00:00Z --start-cursor 1 --end-cursor 2');
		expect(jobRunProblem(mixed, 'timestamp')).toMatch(/cannot be combined with the -ts or -int cursor flags/);
		const integer = parseCommand('dgn build --select job:events --start-cursor 100 --end-cursor 2026-12-15');
		expect(jobRunProblem(integer, 'integer')).toBe('Range bounds are whole numbers.');
	});
	it('keeps a job run\'s date range in the command as its cursor-window flags', () => {
		const ranged = 'dgn build --select orders --full-refresh --start-cursor-ts 2026-11-03T00:00:00Z --end-cursor-ts 2026-11-10T00:00:00Z';
		expect(windowOf(parseCommand(ranged))).toEqual({ type: 'timestamp', start: '2026-11-03T00:00:00Z', end: '2026-11-10T00:00:00Z' });
		expect(windowOf(parseCommand('dgn build --end-cursor-int 1500'))).toEqual({ type: 'integer', start: null, end: '1500' });
		expect(jobRunProblem(parseCommand('dgn build --start-cursor-ts 2026-11-03T00:00:00Z --end-cursor-ts 2026-11-10T00:00:00Z'))).toBeNull();
		expect(jobRunProblem(parseCommand(ranged))).toMatch(/not both/);
		// The server reads a job run's window as two full timestamps, so a half or date-only range is refused before planning.
		expect(jobRunProblem(parseCommand('dgn build --start-cursor-ts 2026-11-03T00:00:00Z'))).toMatch(/start and an end/);
		expect(jobRunProblem(parseCommand('dgn build --start-cursor-ts 2026-11-03 --end-cursor-ts 2026-11-10T00:00:00Z'))).toMatch(/full timestamps/);
		expect(jobRunProblem(parseCommand('dgn build --start-cursor-int 12 --end-cursor-int 1x'))).toMatch(/whole numbers/);
		expect(jobRunProblem(parseCommand('dgn build --start-cursor-int +12 --end-cursor-int 9007199254740993'))).toMatch(/whole numbers/);
	});
	it('refuses a range that builds nothing, as dgn does, on its end flag', () => {
		const range = (flags: string) => rangeProblem(parseCommand(`dgn build --select orders ${flags}`));
		expect(range('--start-cursor-ts 2026-12-10T00:00:00Z --end-cursor-ts 2026-12-09T00:00:00Z')).toEqual({ text: 'The end cursor 2026-12-09T00:00:00Z comes before the start cursor 2026-12-10T00:00:00Z, so nothing would build. Pass an end cursor at or after the start cursor', flag: '--end-cursor-ts' });
		// A time end is the cutoff, so one at the start builds nothing; the day as a date includes it whole (P001).
		expect(range('--start-cursor-ts 2026-12-10T06:00:00Z --end-cursor-ts 2026-12-10T06:00:00Z')).toEqual({ text: 'The end cursor 2026-12-10T06:00:00Z equals the start, so nothing would build. For the whole day, use `--end-cursor 2026-12-10` (or `--end-cursor-ts 2026-12-10`)', flag: '--end-cursor-ts' });
		expect(range('--start-cursor 2026-12-10t00:00:00z --end-cursor 2026-12-10T00:00:00Z')?.flag).toBe('--end-cursor');
		expect(range('--start-cursor-ts 2026-12-10t00:00:00z --end-cursor-ts 2026-12-09t00:00:00z')?.flag).toBe('--end-cursor-ts');
		// A date end includes its whole day: the start's own day is a range of one, the day before is before it.
		expect(range('--start-cursor-ts 2026-12-10 --end-cursor-ts 2026-12-10')).toBeNull();
		expect(range('--start-cursor-ts 2026-12-10T12:00:00Z --end-cursor-ts 2026-12-10')).toBeNull();
		expect(range('--start-cursor-ts 2026-12-10T00:00:00Z --end-cursor-ts 2026-12-09')?.text).toBe('The end cursor 2026-12-09 comes before the start cursor 2026-12-10T00:00:00Z, so nothing would build. Pass an end cursor at or after the start cursor');
		expect(range('--start-cursor-ts 2026-12-10 --end-cursor-ts 2026-12-15')).toBeNull();
		expect(range('--start-cursor-ts 2026-12-10 --end-cursor-ts 2026-12-20')).toBeNull();
		// An end in a day not over yet plans as dgn plans it: only an empty range is refused.
		expect(range('--start-cursor-ts 2026-12-10T00:00:00Z --end-cursor-ts 2026-12-16T00:00:01Z')).toBeNull();
		// Numbers compare as numbers, not text: 900 is before 1200.
		expect(range('--start-cursor-int 1200 --end-cursor-int 900')).toEqual({ text: 'The end cursor 900 comes before the start cursor 1200, so nothing would build. Pass an end cursor at or after the start cursor', flag: '--end-cursor-int' });
		expect(range('--start-cursor-int 1200 --end-cursor-int 0900')?.text).toBe('The end cursor 900 comes before the start cursor 1200, so nothing would build. Pass an end cursor at or after the start cursor');
		expect(range('--start-cursor-int 1200 --end-cursor-int 1200')).toBeNull();
		expect(range('--start-cursor-int 900 --end-cursor-int 1200')).toBeNull();
		expect(range('--start-cursor 1300 --end-cursor 1200')?.flag).toBe('--end-cursor');
		// Each pair is judged as what it takes: days and times after `-ts`, whole numbers after `-int`; dgn refuses the rest for its type.
		expect([range('--start-cursor-int 2026-12-11 --end-cursor-int 2026-12-10'), range('--start-cursor-ts 1300 --end-cursor-ts 1200')]).toEqual([null, null]);
		// A day that doesn't exist, or a time finer than a millisecond, is left to dgn.
		expect(range('--start-cursor-ts 2026-03-03 --end-cursor-ts 2026-02-30')).toBeNull();
		expect(range('--start-cursor-ts 2026-12-10T06:00:00Z --end-cursor-ts 2026-12-10T06:00:00.0005Z')).toBeNull();
		// The hint names the start's day as typed, as dgn renders it.
		expect(range('--start-cursor-ts 2026-12-10T01:00:00+02:00 --end-cursor-ts 2026-12-09T23:00:00Z')?.text).toMatch(/use `--end-cursor 2026-12-10`/);
		// One end alone, or a value still being typed, is left to the other checks.
		expect([range('--end-cursor-ts 2026-12-20T00:00:00Z'), range('--start-cursor-int 1200 --end-cursor-int 9x')]).toEqual([null, null]);
	});
	it('runs a filtered job group as a run of the group, its filter what each member narrows by', () => {
		const run = (text: string) => commandJob(parseCommand(text));
		expect(run('dgn build --select job_group:nightly,failed:run-1+,run:run-1')).toMatchObject({ job: 'nightly', jobGroup: true, narrowing: { select: ['failed:run-1+,run:run-1'] } });
		expect(run('dgn build --select job_group:nightly,tag:finance+ --exclude orders')).toMatchObject({ job: 'nightly', jobGroup: true, narrowing: { select: ['tag:finance+'], exclude: ['orders'] } });
		expect(run('dgn build --select job_group:nightly+')).toBeNull();
	});
});

describe('changed build label', () => {
	it('adds the downstream count in brackets, shorter in a top bar than in the banner', () => {
		expect(changedBuildLabel({ changed: 30, neverBuilt: 0, downstream: 65, failing: null }, 'bar')).toEqual({
			label: 'Build 30 changed',
			extra: ' (+65)',
			tooltip: 'Plan a build of the 30 changed nodes and the 65 downstream nodes they reach. You review the plan before anything runs.'
		});
		expect(changedBuildLabel({ changed: 30, neverBuilt: 0, downstream: 65, failing: null }, 'banner').extra).toBe(' (+65 downstream)');
	});

	it('drops the brackets when nothing downstream runs or the count is unknown', () => {
		expect(changedBuildLabel({ changed: 30, neverBuilt: 0, downstream: 0, failing: null }, 'banner')).toEqual({ label: 'Build 30 changed', extra: null, tooltip: 'Plan a build of the 30 changed nodes. You review the plan before anything runs.' });
		expect(changedBuildLabel({ changed: 1, neverBuilt: 0, downstream: null, failing: null }, 'bar')).toEqual({
			label: 'Build 1 changed',
			extra: null,
			tooltip: 'Plan a build of the 1 changed node and the downstream nodes it reaches. You review the plan before anything runs.'
		});
	});
});

describe('changed build counts', () => {
	it('counts never-built nodes in the plan apart from the changed ones, and labels the button with both', () => {
		const counts = changedBuildCounts(1, { generation: 2, neverBuilt: ['asset:payments', 'asset:refunds'], changed: ['asset:orders'], downstream: [], failing: null });
		expect(counts).toEqual({ changed: 1, neverBuilt: 2, downstream: 0, failing: null });
		expect(changedBuildLabel(counts, 'banner')).toEqual({
			label: 'Build 3',
			extra: null,
			tooltip: 'Plan a build of the 1 changed node and 2 never-built nodes. You review the plan before anything runs.'
		});
		expect(changedBuildLabel({ changed: 1, neverBuilt: 2, downstream: 3, failing: null }, 'banner').tooltip).toBe(
			'Plan a build of the 1 changed node, 2 never-built nodes and the 3 downstream nodes they reach. You review the plan before anything runs.'
		);
		expect(changedBuildLabel({ changed: 0, neverBuilt: 1, downstream: 2, failing: null }, 'bar').tooltip).toBe(
			'Plan a build of the 1 never-built node and the 2 downstream nodes it reaches. You review the plan before anything runs.'
		);
	});

	it('shows the location\'s plan when it names a change, else the definition changes with the downstream unknown', () => {
		expect(changedBuildCounts(4, { generation: 3, neverBuilt: [], changed: ['asset:orders', 'asset:customers'], downstream: ['asset:revenue'], failing: null })).toEqual({ changed: 2, neverBuilt: 0, downstream: 1, failing: null });
		expect(changedBuildCounts(4, { generation: 3, neverBuilt: [], changed: [], downstream: [], failing: null })).toEqual({ changed: 4, neverBuilt: 0, downstream: null, failing: null });
		expect(changedBuildCounts(4, null)).toEqual({ changed: 4, neverBuilt: 0, downstream: null, failing: null });
		expect(changedBuildCounts(4, { generation: 3, neverBuilt: ['asset:regions'], changed: [], downstream: [], failing: null })).toEqual({ changed: 0, neverBuilt: 1, downstream: 0, failing: null });
	});

	it('keeps the planned count of a plan with assets it couldn\'t plan, with them as the tooltip', () => {
		const counts = changedBuildCounts(4, { generation: 3, neverBuilt: [], changed: ['asset:totals'], downstream: [], failing: "Can't plan 1 asset: orders: full_refresh false" });
		expect(counts).toEqual({ changed: 1, neverBuilt: 0, downstream: 0, failing: "Can't plan 1 asset: orders: full_refresh false" });
		expect(changedBuildLabel(counts, 'bar').tooltip).toBe("Plan failing: Can't plan 1 asset: orders: full_refresh false");
	});

	it('shows no planned count while the location\'s plan is failing, and gives the reason as the tooltip', () => {
		const counts = changedBuildCounts(4, { generation: 3, neverBuilt: [], changed: [], downstream: [], failing: 'Asset orders cannot plan a full rebuild' });
		expect(counts).toEqual({ changed: 4, neverBuilt: 0, downstream: null, failing: 'Asset orders cannot plan a full rebuild' });
		expect(changedBuildLabel(counts, 'bar')).toEqual({ label: 'Build 4 changed', extra: null, tooltip: 'Plan failing: Asset orders cannot plan a full rebuild' });
	});
});

describe('the pieces a shown command wraps between', () => {
	it('keeps an option with its value and a quoted value whole, and leaves a switch and its next word apart', () => {
		expect(commandUnits(`dgn build -s a b --full-refresh dim_x --vars '{"day": 7}' --concurrency 8 --changed=definition --start-cursor-int -5`)).toEqual([
			'dgn',
			'build',
			'-s a',
			'b',
			'--full-refresh',
			'dim_x',
			`--vars '{"day": 7}'`,
			'--concurrency 8',
			'--changed=definition',
			'--start-cursor-int -5'
		]);
	});
});
