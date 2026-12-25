// The admin routes People reads and changes, which `dgn server` and `sqb server` both serve: people, their roles,
// service accounts and their keys. The app supplies the request, which signs it, and the CSRF header.
import { ApiError } from "../api-errors";
import type { RoleDefinition, RoleAssignment } from "../access";
import { toAccount, toRoleAssignments, type Account } from "../people";
import type { components } from "../schema";
import type { AuditEntry, AuditQuery } from "../audit";
import { toIssuedKey, toServiceAccount } from "./http-service-accounts";
import type {
  IssuedToken,
  KeyRotation,
  NewPasswordAccount,
  NewServiceAccount,
  RoleAssignmentRequest,
  ServiceAccount,
} from "./types";

type Wire = components["schemas"];

/** A JSON request to the server: refused with an `ApiError`, and ending the session on a 401. */
export type AdminRequest = <T>(
  method: "GET" | "POST",
  path: string,
  body?: unknown,
) => Promise<T>;

export type PeopleClient = {
  listAccounts(): Promise<Account[]>;
  listRoleAssignments(): Promise<RoleAssignment[]>;
  createRoleAssignment(request: RoleAssignmentRequest): Promise<RoleAssignment>;
  deleteRoleAssignment(assignmentId: string): Promise<void>;
  disableAccount(name: string): Promise<Account>;
  enableAccount(name: string): Promise<Account>;
  createPasswordAccount(request: NewPasswordAccount): Promise<Account>;
  listServiceAccounts(): Promise<ServiceAccount[]>;
  createServiceAccount(
    request: NewServiceAccount,
  ): Promise<IssuedToken<ServiceAccount>>;
  rotateServiceAccountKey(
    name: string,
    rotation: KeyRotation,
  ): Promise<IssuedToken<ServiceAccount>>;
  revokeServiceAccountKey(name: string, keyId: string): Promise<ServiceAccount>;
  setServiceAccountDisabled(
    name: string,
    disabled: boolean,
  ): Promise<ServiceAccount>;
  setServiceAccountRole(
    name: string,
    role: Wire["BuiltinRole"],
  ): Promise<ServiceAccount>;
  /** The roles a location's target defines, by its `<location>:<target>` key. */
  listRoles(locationKey: string): Promise<RoleDefinition[]>;
  listAuditEntries(query: AuditQuery): Promise<AuditEntry[]>;
  supports(method: keyof PeopleClient): boolean;
};

/** The `<location>:<target>` key split; a key without a target names the location alone. */
function splitKey(key: string): { locationId: string; target: string } {
  const split = key.indexOf(":");
  return split < 0
    ? { locationId: key, target: "" }
    : { locationId: key.slice(0, split), target: key.slice(split + 1) };
}

/** The People client over `request`; `listRoles` and `listAuditEntries` come from the app, which reads them for other pages too. */
export function peopleClient(
  request: AdminRequest,
  {
    listRoles,
    listAuditEntries,
    unsupported = [],
  }: Pick<PeopleClient, "listRoles" | "listAuditEntries"> & {
    unsupported?: (keyof PeopleClient)[];
  },
): PeopleClient {
  const people = () =>
    request<Wire["PersonSummary"][]>("GET", "/api/admin/people");
  const holdings = () =>
    request<Wire["RoleHoldings"]>("GET", "/api/admin/roles");
  const services = () =>
    request<Wire["ServiceAccountSummary"][]>(
      "GET",
      "/api/admin/service-accounts",
    );
  const changeRole = (body: Wire["RoleAssignmentRequest"]) =>
    request<unknown>("POST", "/api/admin/roles", body);
  async function personNamed(name: string) {
    const person = (await people()).find((p) => p.name === name);
    if (!person) throw new ApiError(`Unknown person ${name}`, 404);
    return person;
  }
  /** The server refuses to disable the last enabled installation administrator. */
  async function changePerson(
    name: string,
    change: Wire["AdministratorChange"],
  ): Promise<Account> {
    await request<unknown>(
      "POST",
      `/api/admin/people/${(await personNamed(name)).principal_id}`,
      change,
    );
    return toAccount(await personNamed(name));
  }
  /** The server numbers service accounts; the pages name them, as they do people. */
  async function serviceAccountPath(name: string): Promise<string> {
    const account = (await services()).find((a) => a.name === name);
    if (!account) throw new ApiError(`No service account named ${name}`, 404);
    return `/api/admin/service-accounts/${account.principal_id}`;
  }
  const client: PeopleClient = {
    listAccounts: async () => (await people()).map(toAccount),
    async listRoleAssignments() {
      // Group members come from the people read; without it, SSO-derived roles stay unlisted, and without
      // the service account read its holders read as people.
      const [held, members, accounts] = await Promise.all([
        holdings(),
        people().catch(() => []),
        services().catch(() => []),
      ]);
      return toRoleAssignments(
        held,
        members,
        new Set(accounts.map((s) => s.name)),
      );
    },
    async createRoleAssignment(given) {
      const person = await personNamed(given.principal);
      const { locationId, target } = given.scope.locationId
        ? splitKey(given.scope.locationId)
        : { locationId: null, target: null };
      await changeRole({
        principal_id: person.principal_id,
        role: given.role,
        location_id: locationId,
        target,
        revoke: false,
      });
      // The server answers only whether it changed anything; an assignment that already existed is found too.
      const found = (await client.listRoleAssignments()).find(
        (a) =>
          a.source === "manual" &&
          a.principal.name === given.principal &&
          a.role === given.role &&
          a.scope.locationId === given.scope.locationId,
      );
      if (!found)
        throw new ApiError(
          `${given.role} was not given to ${given.principal}`,
          409,
        );
      return found;
    },
    async deleteRoleAssignment(assignmentId) {
      const held = (await holdings()).assignments.find(
        (a) => a.assignment_id === assignmentId,
      );
      if (!held)
        throw new ApiError("That role assignment no longer exists", 404);
      await changeRole({
        principal_id: held.principal_id,
        role: held.role_key,
        location_id: held.location_id ?? null,
        target: held.target ?? null,
        revoke: true,
      });
    },
    disableAccount: (name) => changePerson(name, "disable"),
    enableAccount: (name) => changePerson(name, "enable"),
    /** The server offers this only under password sign-in. */
    async createPasswordAccount(account) {
      await request<unknown>("POST", "/api/auth/password/people", {
        name: account.name,
        password: account.password,
        role: account.role,
      });
      return toAccount(await personNamed(account.name));
    },
    listServiceAccounts: async () => (await services()).map(toServiceAccount),
    createServiceAccount: async (account) =>
      toIssuedKey(
        await request<Wire["IssuedServiceKey"]>(
          "POST",
          "/api/admin/service-accounts",
          {
            name: account.name,
            description: account.description,
            role: account.role,
          },
        ),
      ),
    rotateServiceAccountKey: async (name, rotation) =>
      toIssuedKey(
        await request<Wire["IssuedServiceKey"]>(
          "POST",
          `${await serviceAccountPath(name)}/keys`,
          { overlap_minutes: rotation.overlapMinutes },
        ),
      ),
    revokeServiceAccountKey: async (name, keyId) =>
      toServiceAccount(
        await request<Wire["ServiceAccountSummary"]>(
          "POST",
          `${await serviceAccountPath(name)}/keys/${encodeURIComponent(keyId)}/revoke`,
        ),
      ),
    setServiceAccountDisabled: async (name, disabled) =>
      toServiceAccount(
        await request<Wire["ServiceAccountSummary"]>(
          "POST",
          `${await serviceAccountPath(name)}/disabled`,
          { disabled },
        ),
      ),
    setServiceAccountRole: async (name, role) =>
      toServiceAccount(
        await request<Wire["ServiceAccountSummary"]>(
          "POST",
          `${await serviceAccountPath(name)}/role`,
          { role },
        ),
      ),
    listRoles,
    listAuditEntries,
    supports: (method) => !unsupported.includes(method),
  };
  return client;
}
