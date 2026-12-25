import { describe, expect, it } from 'vitest';
import { groupMembersOf } from './group-waits';

describe('groupMembersOf', () => {
	it("steps a group's members by what they wait for, in the server's run order rather than by name", () => {
		const members = groupMembersOf([
			{ job_key: 'stock', waits_for: [], not_waited_for: [], reasons: [] },
			{ job_key: 'orders', waits_for: [], not_waited_for: [], reasons: [] },
			{ job_key: 'customers', waits_for: ['orders'], not_waited_for: [], reasons: [{ upstream_job: 'orders', from_node: 'asset:orders', to_node: 'asset:customers' }] },
			{ job_key: 'audit', waits_for: ['customers', 'stock'], not_waited_for: ['orders'], start_by: { time: '06:00', timezone: 'Europe/London' } }
		]);
		expect(members.map((m) => [m.jobKey, m.stage, m.upstream.map((u) => u.jobKey)])).toEqual([
			['stock', 0, []],
			['orders', 0, []],
			['customers', 1, ['orders']],
			['audit', 2, ['customers', 'stock']]
		]);
		expect(members.flatMap((m) => m.upstream.map((u) => u.source))).toEqual([null, null, null]);
		expect(members[2].reasons).toEqual([{ upstreamJob: 'orders', fromNode: 'asset:orders', toNode: 'asset:customers' }]);
		expect(members.map((m) => m.startBy)).toEqual([null, null, null, { time: '06:00', timezone: 'Europe/London' }]);
		expect(members[3].notWaitedFor).toEqual(['orders']);
	});
});
