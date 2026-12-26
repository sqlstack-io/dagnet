import { describe, expect, it } from 'vitest';
import type { Run } from '../runs';
import { narrowingFact, runFacts } from './facts';

const TAG = { text: 'partial', title: 'Ran part of the job' };
const own = { work: null, selected: null, narrowed: [], retried: 0, versions: [], versionsTitle: '' };
const rerun = {
	kind: 'job',
	origin: 'rerun',
	jobKey: 'orders_job',
	parentRunId: null,
	triggerId: null,
	rerunOfRunId: 'run-0a1b2c3d-4e5f-6789-abcd-ef0123456789',
	versionPolicy: 'latest',
	snapshotGeneration: 3,
	skippedVersions: [],
	requestedBy: { name: 'ada@example.com', displayName: 'Ada' }
} as unknown as Run;

describe('a narrowed run’s facts beside its title', () => {
	it('keeps a rerun of 23 selectors to its tag and node count, with no selector text', () => {
		const select = Array.from({ length: 23 }, (_, i) => `asset:node_${i}+,run:run-0a1b2c3d-4e5f-6789-abcd-ef0123456789`);
		const facts = runFacts(rerun, { ...own, selected: 24, narrowed: [narrowingFact({ select, exclude: [] }, TAG)] });
		const line = facts.map((f) => f.text).join(' · ');
		expect(line).toBe('job · rerun of 0a1b2c3d · partial · 24 nodes · by Ada');
		expect(line).not.toContain('node_');
	});

	it('shows one or two short selectors inline, after the tag', () => {
		expect(narrowingFact({ select: ['asset:orders+'], exclude: [] }, TAG).text).toBe('partial: asset:orders+');
		expect(narrowingFact({ select: ['asset:orders', 'asset:customers'], exclude: [] }, TAG).text).toBe('partial: asset:orders asset:customers');
	});

	it('keeps to the tag when one selector is long, or the narrowing excludes', () => {
		expect(narrowingFact({ select: [`asset:${'x'.repeat(80)}`], exclude: [] }, TAG).text).toBe('partial');
		expect(narrowingFact({ select: ['asset:orders'], exclude: ['asset:customers'] }, TAG).text).toBe('partial');
	});
});
