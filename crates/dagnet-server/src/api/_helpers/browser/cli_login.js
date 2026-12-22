"use strict";

window.addEventListener("hashchange", () => location.reload());
const element = (id) => document.getElementById(id);
const storageKey = "__COMMAND__.cli.handoff";
const handoff = location.hash.slice(1) || sessionStorage.getItem(storageKey) || "";
const publishing = handoff.startsWith("publish:");
const code = publishing ? handoff.slice(8) : handoff;
const decision = "/api/auth/cli/publication/decision";
if (publishing) {
  document.title = element("title").textContent = "Replace the default snapshot?";
  element("command").textContent = "__COMMAND__ publish";
  element("approve").textContent = "Publish default";
}
history.replaceState(null, "", location.pathname);
const valid = /^[0-9a-f-]{36}\.[0-9a-f]{64}$/i.test(code);
if (valid) sessionStorage.setItem(storageKey, handoff);
const message = (text) => { element("message").textContent = text; };
const csrf = () => document.cookie.split(";").map((part) => part.trim()).find((part) => part.startsWith("__CSRF_COOKIE__="))?.split("=")[1] || "";

async function request(path, body) {
  return fetch(path, { method: "POST", credentials: "same-origin", headers: { "Content-Type": "application/json", "__CSRF_HEADER__": csrf() }, body: JSON.stringify(body) });
}

async function current() {
  if (document.body.dataset.method === "proxy") {
    element("account").textContent = "Signed in through your organization";
    return confirmRequest();
  }
  const response = await fetch("/api/auth/session", { credentials: "same-origin" });
  if (!response.ok) {
    message("Sign in before authorizing your CLI.");
    element(document.body.dataset.method === "password" ? "password" : "sso").hidden = false;
    return;
  }
  const identity = await response.json();
  for (const id of ["password", "sso"]) element(id).hidden = true;
  element("account").textContent = `Signed in as person ${identity.principal_id}`;
  return confirmRequest();
}

async function confirmRequest() {
  if (publishing) {
    const response = await request(decision, [code, null]);
    if (!response.ok) { message("Request expired or you lack snapshot.publish permission. Nothing was published."); return; }
    const { location_id, target, checkout: { source, changed_files } } = await response.json();
    const fields = [
      `Target: ${JSON.stringify(target)}`, `Location: ${location_id}`,
      `Branch: ${JSON.stringify(source.branch ?? "unavailable")}`,
      `Commit: ${JSON.stringify(source.commit ?? "unavailable")}`,
      `Bundle SHA-256: ${source.code_hash}`,
      source.dirty ? "Uncommitted changes:" : "No uncommitted changes reported.",
      ...changed_files.map(file => JSON.stringify(file)),
    ];
    element("details").textContent = fields.join("\n");
  }
  element("confirmation").hidden = false;
  message(publishing ? "Scheduled runs will use this checkout after it compiles. Check the details reported by your CLI." : "Check that the verification code matches your terminal before authorizing.");
}

element("password").addEventListener("submit", async (event) => {
  event.preventDefault();
  const button = element("password").querySelector("button");
  button.disabled = true;
  try {
    const response = await request("/api/auth/password/login", { username: element("username").value, password: element("password-value").value });
    if (!response.ok) { message("Sign-in was rejected. Check your credentials, or wait before trying again."); return; }
    await current();
  } catch { message("Could not reach __PRODUCT__. Try signing in again."); }
  finally { element("password-value").value = ""; button.disabled = false; }
});

element("sso").addEventListener("click", () => {
  document.cookie = "__RETURN_COOKIE__=1; Secure; SameSite=Lax; Path=/; Max-Age=300";
  location.assign("/api/auth/oidc/login");
});

async function decide(approve) {
  element("approve").disabled = true;
  element("cancel").disabled = true;
  try {
    const response = publishing ? await request(decision, [code, approve]) : await request("/api/auth/cli/approve", { browser_code: code, approve });
    if (publishing) {
      sessionStorage.removeItem(storageKey);
      element("confirmation").hidden = true;
      if (!response.ok) { message("Could not confirm this request. Check your terminal."); return; }
      message(approve ? "Publication approved. Check your terminal for the compile result." : "Publication cancelled. The default snapshot is unchanged.");
      return;
    }
    if (!response.ok) { message("This sign-in is no longer available. Start __COMMAND__ login again."); return; }
    sessionStorage.removeItem(storageKey);
    element("confirmation").hidden = true;
    message(approve ? "CLI authorized. Return to your terminal to finish signing in." : "CLI sign-in cancelled. No CLI credential was issued.");
  } catch { message("Could not confirm the decision. Start __COMMAND__ login again."); }
}
element("approve").addEventListener("click", () => decide(true));
element("cancel").addEventListener("click", () => decide(false));

if (!valid) {
  sessionStorage.removeItem(storageKey);
  message("Start __COMMAND__ login in your terminal to open a valid sign-in request.");
} else {
  element("code").textContent = code.split(".")[1].slice(0, 8).toUpperCase();
  current().catch(() => message("Could not reach __PRODUCT__. Start __COMMAND__ login again."));
}
