import { describe, expect, it } from 'vitest';
import { toPlatformHealth } from './scheduler';

describe('toPlatformHealth', () => {
	it('reports the lease holder and the servers that checked in, keeping a role or version a server leaves out unknown', () => {
		const leading = toPlatformHealth({
			scheduler_leader: true,
			scheduler_lease_expires_at: '2026-11-08T12:00:10Z',
			scheduler_lease_holder: 'server-b',
			scheduler_lease_epoch: 4,
			servers: [
				{ server_id: 'server-b', last_seen_at: '2026-11-08T12:00:00Z', scheduler: true, version: '1.2.0' },
				{ server_id: 'server-a', last_seen_at: '2026-11-08T11:59:30Z' }
			]
		});
		expect(leading).toEqual({
			scheduler: {
				lease: { holder: 'server-b', epoch: 4, expiresAt: '2026-11-08T12:00:10Z' },
				instances: [
					{ instanceId: 'server-b', version: '1.2.0', schedulerEnabled: true, lastSeenAt: '2026-11-08T12:00:00Z' },
					{ instanceId: 'server-a', version: null, schedulerEnabled: null, lastSeenAt: '2026-11-08T11:59:30Z' }
				]
			}
		});
	});

	it('has no lease once the last one ran out, even though its expiry is still reported', () => {
		expect(toPlatformHealth({ scheduler_leader: false, scheduler_lease_expires_at: '2026-11-08T11:50:00Z' }).scheduler.lease).toBeNull();
	});
});
