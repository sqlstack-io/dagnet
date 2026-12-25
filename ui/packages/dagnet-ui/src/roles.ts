// A server's role overview as the role pages show it; the host words its built-in roles.
import type { BuiltInRole, RoleAssignment, RoleDefinition } from './access';

/** The fields of a role overview these read, as every host's server sends them. */
export type RoleOverviewWire<A extends string = string> = {
	key: string;
	builtin: boolean;
	description?: string | null;
	grants: { nodes: string[]; permissions: A[]; matched: Record<string, string[]> }[];
	holders: number;
};

/** A role with what each selector matched at the latest publish, who holds it here, and its published definition. */
export type RoleDetail<A extends string = string> = RoleDefinition<A> & {
	selectors: { selector: string; nodes: string[] }[];
	assignments: RoleAssignment[];
	definition: string | null;
};

/** A role as the Roles list shows it; `describe` words a built-in role, whose actions the server owns. */
export function toRoleDefinition<A extends string>(wire: RoleOverviewWire<A>, describe: (role: BuiltInRole) => string): RoleDefinition<A> {
	return {
		name: wire.key,
		source: wire.builtin ? 'built_in' : 'project',
		description: wire.builtin ? describe(wire.key as BuiltInRole) : (wire.description ?? ''),
		grants: wire.grants.map((g) => ({ nodes: g.nodes, permissions: g.permissions })),
		holders: wire.holders
	};
}

/** Whether an assignment applies to this location key: everywhere, the whole location, or this target. */
function covers(assignment: RoleAssignment, locationKey: string): boolean {
	const scope = assignment.scope.locationId;
	return scope === null || scope === locationKey || locationKey.startsWith(`${scope}:`);
}

/** One role with what each selector matched at the latest publish and who holds it at `locationKey` (`<location>:<target>`). */
export function roleDetailOf<A extends string>(
	wire: RoleOverviewWire<A>,
	assignments: RoleAssignment[],
	locationKey: string,
	describe: (role: BuiltInRole) => string
): RoleDetail<A> {
	return {
		...toRoleDefinition(wire, describe),
		selectors: wire.grants.flatMap((g) => g.nodes.map((selector) => ({ selector, nodes: g.matched[selector] ?? [] }))),
		assignments: assignments.filter((a) => a.role === wire.key && covers(a, locationKey)),
		definition: wire.builtin ? null : JSON.stringify({ description: wire.description, grants: wire.grants.map(({ nodes, permissions }) => ({ nodes, permissions })) }, null, 2)
	};
}
