import { describe, expect, it } from 'vitest';
import type { Run } from '../runs';
import { rerunChoices } from './rerun-choices';

const detail = (status: string, unfinished: string[], run: Partial<Run> = {}) => ({ run: { status, kind: 'job', rewriteHistory: false, ...run } as unknown as Run, rerunFromFailureNodes: unfinished });
const all = () => true;

describe('rerun of a cancelled run', () => {
	it.each([
		['with unfinished steps', ['asset:fulfil[pack]', 'asset:fulfil[ship]'], 'from_failure', null],
		['with every step finished', [], 'all', 'Nothing failed, was cancelled or was skipped in this run']
	] as const)('%s', (_, unfinished, expectedFirstOffered, expectedReason) => {
		const choices = rerunChoices(detail('cancelled', [...unfinished]), [], all);
		expect(choices.find((c) => !c.disabledReason)?.mode).toBe(expectedFirstOffered);
		expect(choices.find((c) => c.mode === 'from_failure')?.disabledReason).toBe(expectedReason);
	});
});

// A rerun is a plain build, which never rewrites history: run.rerun covers it within
// the run and run.adhoc covers it whole, whatever the run it came from did.
describe('who may open a rerun of a run that rewrote history', () => {
	it.each([
		['run.rerun alone', ['run.rerun'], true],
		['run.adhoc alone', ['run.adhoc'], true],
		['neither', ['view'], false]
	] as const)('%s', (_, held, expectedOpen) => {
		const can = (c: string) => (held as readonly string[]).includes(c);
		expect(rerunChoices(detail('failed', ['asset:orders'], { rewriteHistory: true }), [], can).find((c) => c.mode === 'all')?.disabledReason === null).toBe(expectedOpen);
	});
});

describe('the choices offered', () => {
	it('puts a selection first, names up to three of it, and words the whole rerun by the run’s kind', () => {
		const choices = rerunChoices(detail('failed', ['asset:a'], { kind: 'job_group' } as Partial<Run>), ['a', 'b', 'c', 'd'], all);
		expect(choices.map((c) => [c.mode, c.label, c.help])).toEqual([
			['selected', 'Rerun 4 selected nodes', 'Runs only a, b, c…'],
			['from_failure', 'Rerun from failure', '1 unfinished node'],
			['all', 'Rerun all', 'Whole job group']
		]);
		expect(rerunChoices(detail('success', [], { kind: 'adhoc' } as Partial<Run>), [], all).at(-1)!.help).toBe('Whole selection');
	});

	it('offers nothing while the run is still going, saying why on every choice', () => {
		const choices = rerunChoices(detail('running', ['asset:a']), ['a'], all);
		expect(new Set(choices.map((c) => c.disabledReason))).toEqual(new Set(['Wait for the run to finish, or cancel it first']));
	});
});
