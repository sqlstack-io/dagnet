// The People pages' host: who is looking and what they may do, the roles' locations, and the admin routes of `dgn server`.
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { ApiError } from "@sqlstack/dagnet-ui/api-errors";
import {
  peopleClient,
  type AdminRequest,
} from "@sqlstack/dagnet-ui/people-page/client";
import { usePeopleHost } from "@sqlstack/dagnet-ui/people-page/host";
import { csrfToken } from "@sqlstack/dagnet-ui/shell/session";
import { PRODUCT, openRow, to } from "$lib/app";
import { useNow } from "$lib/now.svelte";
import { auditActionLabel } from "$lib/permissions";
import { person } from "$lib/person.svelte";
import { place } from "$lib/place.svelte";
import { createResource } from "$lib/resource.svelte";
import { listAuditEntries, listRoles } from "$lib/settings";

const request: AdminRequest = async <T>(
  method: "GET" | "POST",
  path: string,
  body?: unknown,
): Promise<T> => {
  const headers: Record<string, string> = { accept: "application/json" };
  if (method === "POST") {
    headers["content-type"] = "application/json";
    headers["x-dgn-csrf"] = csrfToken(document.cookie, "__Host-dgn-csrf");
  }
  const response = await fetch(path, {
    method,
    credentials: "same-origin",
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (response.status === 401) person.sessionEnded();
  if (!response.ok)
    throw new ApiError(
      (await response.text()) || response.statusText,
      response.status,
    );
  const text = await response.text();
  return (text ? JSON.parse(text) : null) as T;
};

/** The `<location>:<target>` key roles are scoped by, split again for the roles read. */
function scopeOf(key: string) {
  const split = key.indexOf(":");
  return { locationId: key.slice(0, split), target: key.slice(split + 1) };
}

const client = peopleClient(request, {
  listRoles: (key) => listRoles(scopeOf(key)),
  listAuditEntries: (query) => listAuditEntries(query),
});

/** Shows the People pages through `dgn server`; call it as a People route's component starts, since its clock ticks with it. */
export function usePeople() {
  const now = useNow();
  usePeopleHost({
    can: (capability) => place.can(capability),
    get now() {
      return now.value;
    },
    get user() {
      return person.bootstrap ? { name: person.bootstrap.access.name } : null;
    },
    get locations() {
      return place.choices.map((l) => ({
        id: `${l.location_id}:${l.target}`,
        name: l.name,
      }));
    },
    get passwordSignIn() {
      return person.bootstrap?.login_mode === "password";
    },
    client,
    // The pages read again after each change they make; the admin reads have no change signal.
    resource: (load) =>
      createResource(() => load(client), [], { serverWide: true }),
    get url() {
      return page.url;
    },
    replaceUrl: (url) =>
      void goto(url, { replaceState: true, noScroll: true, keepFocus: true }),
    to,
    openRow,
    auditActionLabel,
    product: PRODUCT,
    cli: "dgn",
    serviceAccountDocs: null,
    setPageRefresh: () => {},
  });
}
