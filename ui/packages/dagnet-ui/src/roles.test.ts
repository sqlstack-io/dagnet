import { describe, expect, it } from 'vitest';
import type { RoleAssignment } from './access';
import { roleDetailOf, toRoleDefinition } from './roles';

const support = {
	key: 'support',
	builtin: false,
	description: 'Answer order questions',
	grants: [{ nodes: ['tag:orders'], permissions: ['view', 'view.evidence'], matched: { 'tag:orders': ['customers', 'orders'] } }],
	holders: 2
};
const describeBuiltIn = (role: string) => `The ${role} role`;
const assignment = (id: string, role: string, locationId: string | null): RoleAssignment => ({
	id,
	principal: { kind: 'user', name: id, displayName: id },
	role,
	scope: { locationId },
	source: 'manual',
	ssoGroup: null
});

describe('toRoleDefinition', () => {
	it('words built-in roles through the host and keeps a custom role published description', () => {
		const viewer = toRoleDefinition({ key: 'viewer', builtin: true, grants: [{ nodes: [], permissions: ['view'], matched: {} }], holders: 0 }, describeBuiltIn);
		expect(viewer).toMatchObject({ source: 'built_in', description: 'The viewer role' });
		expect(toRoleDefinition(support, describeBuiltIn)).toMatchObject({ source: 'project', description: 'Answer order questions', holders: 2 });
	});
});

describe('roleDetailOf', () => {
	it('lists assignments everywhere, on the whole location, or on this target only', () => {
		const detail = roleDetailOf(
			support,
			[
				assignment('everywhere', 'support', null),
				assignment('location', 'support', 'l1'),
				assignment('target', 'support', 'l1:development'),
				assignment('other-target', 'support', 'l1:production'),
				assignment('other-location', 'support', 'l2'),
				assignment('other-role', 'viewer', null)
			],
			'l1:development',
			describeBuiltIn
		);
		expect(detail.assignments.map((a) => a.id)).toEqual(['everywhere', 'location', 'target']);
		expect(detail.selectors).toEqual([{ selector: 'tag:orders', nodes: ['customers', 'orders'] }]);
		expect(JSON.parse(detail.definition ?? '')).toEqual({ description: 'Answer order questions', grants: [{ nodes: ['tag:orders'], permissions: ['view', 'view.evidence'] }] });
	});

	it('has no definition text for built-in roles', () => {
		expect(roleDetailOf({ key: 'admin', builtin: true, grants: [], holders: 1 }, [], 'l1:development', describeBuiltIn).definition).toBeNull();
	});
});
