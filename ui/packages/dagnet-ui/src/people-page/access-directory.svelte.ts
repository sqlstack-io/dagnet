import type { Account } from "../people";
import type { RoleAssignment, RoleDefinition } from "../access";
import { peopleHost } from "./host";

/**
 * Accounts with their role assignments and the roles of every location: what the People pages show.
 * Must be created during component initialisation.
 */
export function createAccessDirectory() {
  const app = peopleHost();
  const canAssign = () => app.can("role.assign");
  const accounts = app.resource((client) =>
    app.can("user.manage") || canAssign()
      ? client.listAccounts().catch(() => [] as Account[])
      : Promise.resolve([] as Account[]),
  );
  const assignments = app.resource((client) =>
    canAssign()
      ? client.listRoleAssignments()
      : Promise.resolve([] as RoleAssignment[]),
  );
  const roles = app.resource(async (client) => {
    const map = new Map<string, RoleDefinition[]>();
    if (!canAssign() || !client.supports("listRoles")) return map;
    const locations = app.locations;
    const lists = await Promise.all(
      locations.map((l) => client.listRoles(l.id)),
    );
    locations.forEach((l, i) => map.set(l.id, lists[i]));
    return map;
  });

  const rolesByLocation = $derived(
    roles.data ?? new Map<string, RoleDefinition[]>(),
  );
  const allRoles = $derived([
    ...new Map(
      [...rolesByLocation.values()].flat().map((r) => [r.name, r]),
    ).values(),
  ]);

  return {
    accounts,
    assignments,
    roles,
    get rolesByLocation() {
      return rolesByLocation;
    },
    get allRoles() {
      return allRoles;
    },
    assignmentsOf: (name: string) =>
      (assignments.data ?? []).filter((a) => a.principal.name === name),
    refresh() {
      accounts.refresh();
      assignments.refresh();
      roles.refresh();
    },
  };
}

export type AccessDirectory = ReturnType<typeof createAccessDirectory>;
