import type { Account } from "../people";
import { peopleHost } from "./host";
import type { RoleChange } from "./types";

/** Give a person's new role everywhere, then take back the assignments it replaces, so they never lose access in between. */
const host = () => peopleHost();

export async function changeRole(
  principal: string,
  change: RoleChange,
): Promise<void> {
  if (change.give)
    await host().client.createRoleAssignment({
      principal,
      role: change.give,
      scope: { locationId: null },
    });
  for (const id of change.revoke) await host().client.deleteRoleAssignment(id);
}

/** Enable a disabled account, or disable an enabled one. */
export async function setAccountEnabled(a: Account): Promise<void> {
  await (a.disabled
    ? host().client.enableAccount(a.name)
    : host().client.disableAccount(a.name));
}
