// What the People pages show and send: rows' roles, service accounts and their keys, and the changes an admin makes.
import type { BuiltInRole, RoleAssignment } from "../access";
import type { Principal } from "../principal";

/** The built-in roles a row's dropdown offers, lowest first. */
export type BuiltinRole = "viewer" | "operator" | "developer" | "admin";

/**
 * What a People row shows for a person's role:
 * - `single`: one role everywhere, changeable inline when it was given by hand (or is only the default);
 * - `locked`: one role everywhere from SSO or a policy file, changed where it is set;
 * - `mixed`: roles that differ by location, or more than one, managed on their page.
 */
export type RoleChoice =
  | { kind: "single"; role: string; given: RoleAssignment | null }
  | { kind: "locked"; role: string; from: string }
  | { kind: "mixed" };

/** What changing a row's role does: give the new role everywhere, then take back the assignments it replaces. */
export type RoleChange = { give: BuiltinRole | null; revoke: string[] };

/** The People page's tabs; `service-accounts` is `?tab=service-accounts`. */
export type PeopleTab = "people" | "service-accounts";

/** When a rotation stops the old key: now, or after this many minutes. */
export type OverlapChoice = "now" | "15" | "60" | "1440";

/** How a service account row reads: working, part-way through a rotation, disabled, or not used yet. */
export type ServiceState = "active" | "rotating" | "disabled" | "unused";

/** An API key of a service account; the server stores only a hash. */
export type ServiceAccountKey = {
  id: string;
  /** Non-secret start of the key, shown for identification. */
  prefix: string;
  createdAt: string;
  /** Who made it; null when the control-store owner did, with the CLI. */
  createdBy: string | null;
  /** The last request it authenticated that wasn't refused. */
  lastUsedAt: string | null;
  /** When a key replaced by a rotation stops working; null for the current key. */
  expiresAt: string | null;
  /** `imported` keys were chosen by an operator with the CLI's `--key-from-env`. */
  origin: "issued" | "imported";
};

/** A principal for automation: roles and audit entries like a person, but signs in only with an API key. */
export type ServiceAccount = Principal & {
  kind: "service";
  /** What uses it, e.g. "Deploy script in the release pipeline". */
  description: string | null;
  /** The built-in role it has everywhere; null when it has none. */
  role: BuiltInRole | null;
  createdAt: string;
  /** Who added it; null when the control-store owner did, with the CLI. */
  createdBy: string | null;
  /** The newest use of any of its keys. */
  lastUsedAt: string | null;
  /** Disabled accounts' keys stop working at once; enabling makes the same keys work again. */
  disabled: boolean;
  /** Keys that work, or will once enabled: the current key, then any old key still in a rotation overlap. */
  keys: ServiceAccountKey[];
};

/** A key the server returns only this once, with what it belongs to. */
export type IssuedToken<T> = { token: T; secret: string };

/** A service account to add: its name, what uses it and its role. */
export type NewServiceAccount = {
  name: string;
  description: string | null;
  role: BuiltInRole;
};

/** A rotation: how many minutes the old key keeps working, or null to stop it at once. */
export type KeyRotation = { overlapMinutes: number | null };

/** A person to add who signs in with a password: their sign-in name, first password and a built-in role everywhere, or none for the default role only. */
export type NewPasswordAccount = {
  name: string;
  password: string;
  role: BuiltInRole | null;
};

/** A role to give: everywhere when `locationId` is null, otherwise on one `<location>:<target>`. */
export type RoleAssignmentRequest = {
  principal: string;
  role: string;
  scope: { locationId: string | null };
};
