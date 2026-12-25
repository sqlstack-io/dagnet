import { describe, expect, it } from 'vitest';
import { cantRunKeys, cantRunReason, cantRunRows, fixText, needsText, runCantRun, sinkBlocks, sinkLines, willRunCount, type PlanCantRun } from './cant-run';

const payments: PlanCantRun = {
	reason: 'missing_secret',
	provider: 'payments_api',
	path: 'providers/payments_api.py',
	variables: ['PAYMENTS_API_TOKEN'],
	nodes: ['asset:raw_payments'],
	readers: ['asset:clean_payments', 'asset:payment_totals'],
	sinks: [],
	env_file: '.env'
};
const chatSink: PlanCantRun = { ...payments, provider: 'chat', variables: ['CHAT_URL'], nodes: [], readers: [], sinks: ['run_log'] };

describe('a plan with nodes that cannot run', () => {
	it('lists the provider users before their readers, once each', () => {
		expect(cantRunKeys([payments, { ...payments, provider: 'other', nodes: ['asset:clean_payments'], readers: [] }])).toEqual([
			'asset:raw_payments',
			'asset:clean_payments',
			'asset:payment_totals'
		]);
	});

	it('says why Run is disabled and what leaves them out', () => {
		expect(cantRunReason([payments])).toBe('Run is disabled: 1 missing secret. Fix it and plan again, or leave those 3 nodes out.');
	});

	it('names what the provider stops and how to fix it, in the host binary’s words', () => {
		expect(needsText(payments)).toBe('raw_payments and the 2 nodes that read it (clean_payments, payment_totals)');
		expect(fixText(payments, 'plan again', 'dgn')).toBe(
			'set PAYMENTS_API_TOKEN in .env, then restart the location (in dgn dev, press r), or in the environment the location (or dgn dev) was started with, then restart it; after that, plan again'
		);
		expect(fixText({ ...payments, env_file: null }, 'plan again', 'dgn')).toBe('set PAYMENTS_API_TOKEN in the environment the location (or dgn dev) was started with, then restart it; after that, plan again');
	});

	it('gives each node its reason, readers naming the blocked node they read', () => {
		const upstream: Record<string, string[]> = { 'asset:clean_payments': ['asset:raw_payments'], 'asset:payment_totals': ['asset:clean_payments'] };
		expect(cantRunRows([payments], (key) => upstream[key] ?? [])).toEqual([
			{ key: 'asset:raw_payments', uses: true, why: 'provider payments_api: PAYMENTS_API_TOKEN not set' },
			{ key: 'asset:clean_payments', uses: false, why: 'reads raw_payments' },
			{ key: 'asset:payment_totals', uses: false, why: 'reads clean_payments' }
		]);
	});
});

describe('a run that hit missing secrets', () => {
	const message = "provider payments_api: PAYMENTS_API_TOKEN not set (missing from the location's environment and from .env)";
	const at = { runId: 'r1', startedAt: null };
	const nodes = [
		{ ...at, nodeKey: 'asset:raw_payments', status: 'failed', errorCode: 'X042', errorMessage: message, skippedBecauseOf: null },
		{ ...at, nodeKey: 'asset:clean_payments', status: 'skipped', errorCode: null, errorMessage: null, skippedBecauseOf: { nodeKey: 'asset:raw_payments' } },
		{ ...at, nodeKey: 'asset:payment_totals', status: 'skipped', errorCode: null, errorMessage: null, skippedBecauseOf: { nodeKey: 'asset:clean_payments' } },
		{ ...at, nodeKey: 'asset:orders', status: 'failed', errorCode: 'Q001', errorMessage: 'boom', skippedBecauseOf: null }
	] as const;

	it('reads each provider, its failed nodes and what was skipped because of them, by the host’s error code', () => {
		expect(runCantRun([...nodes], [{ id: 'r1', statusReason: null }], 'X042')).toEqual([{ ...payments, path: '' }]);
	});

	it('reads nothing when the host’s code is another one', () => {
		expect(runCantRun([...nodes], [{ id: 'r1', statusReason: null }], 'D012')).toEqual([]);
	});
});

describe('what a plan can run when secrets are missing', () => {
	it('counts Will run without the nodes it can not run', () => {
		expect(willRunCount(90, [payments])).toBe(87);
		expect(willRunCount(2, [payments])).toBe(0);
	});

	it('says a sink stops the whole plan, counts it as no node, and offers no way around it', () => {
		expect(cantRunKeys([chatSink])).toEqual([]);
		expect(sinkBlocks([chatSink])).toBe(true);
		expect(sinkBlocks([payments])).toBe(false);
		expect(sinkLines([chatSink])).toEqual(['sink run_log needs CHAT_URL; every run uses sinks']);
		// Each member of a group plan reports the sink; it is said once.
		expect(sinkLines([chatSink, chatSink])).toEqual(['sink run_log needs CHAT_URL; every run uses sinks']);
		expect(willRunCount(90, [payments, chatSink])).toBe(0);
		expect(cantRunReason([payments, chatSink])).toBe('Run is disabled: sink run_log needs CHAT_URL; every run uses sinks. Fix it and plan again.');
	});
});
