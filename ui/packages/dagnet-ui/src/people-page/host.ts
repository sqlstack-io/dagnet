// What the People pages need of the app that shows them: who is looking and what they may do, the clock, the
// locations roles are scoped to, the client for the admin routes, the address bar and the product's own words.
import type { Resource } from "@sqlstack/ui-kit/list/resource";
import type { LocationName } from "../access";
import type { PeopleClient } from "./client";

/** The permissions the pages ask about. */
export type PeopleCapability = "user.manage" | "role.assign" | "audit.view";

export type PeopleHost = {
  can(capability: PeopleCapability): boolean;
  /** The clock relative times read; a reactive getter. */
  readonly now: number;
  /** The person looking; null before the session is read. */
  readonly user: { name: string } | null;
  /** Every location and target roles can be scoped to, keyed `<location>:<target>`. */
  readonly locations: LocationName[];
  /** People sign in with a password the server keeps, so an admin adds them here; otherwise they arrive by signing in. */
  readonly passwordSignIn: boolean;
  client: PeopleClient;
  /** A read through the client, loaded again when the person refreshes. Create it while a component starts. */
  resource<T>(load: (client: PeopleClient) => Promise<T>): Resource<T>;
  /** The page's address now; a reactive getter. */
  readonly url: URL;
  /** Replaces the address without a new history entry. */
  replaceUrl(url: URL): void;
  /** A link inside the app. */
  to(path: string): string;
  /** Opens `path` in a new tab, for a modifier click on a row. */
  openRow(event: MouseEvent, path: string): void;
  /** An audited action in words, such as "Run jobs" for `job.run`. */
  auditActionLabel(action: string): string;
  /** The product people call with a service account's key, such as `SQLBuild`. */
  product: string;
  /** Its command line, such as `sqb`, for sign-in and service account commands. */
  cli: string;
  /** Where the product documents service accounts; null when it has no page for them. */
  serviceAccountDocs: string | null;
  /** Registers what the page reads again when the person asks for fresh data; null when the page closes. */
  setPageRefresh(refresh: (() => void) | null): void;
};

let current: PeopleHost | null = null;

/** Reads people and roles through `host` from now on. */
export function usePeopleHost(host: PeopleHost) {
  current = host;
}

export function peopleHost(): PeopleHost {
  if (!current)
    throw new Error("The app sets its people host before a People page opens.");
  return current;
}
