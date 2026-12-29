//! A CLI-only random secret can be exchanged only after an explicit browser decision.

use dagnet_server::api::constants::{CLI_LOGIN_PAGE, HTTP_LOGIN_ALLOWED, HTTP_LOGIN_HEADER};
use std::fmt::Write;
use std::time::{Duration, Instant};

use chrono::Utc;
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use serde_json::json;

use crate::person_login::constants::{KEYS_ONLY_MODE, LOGIN_SECONDS, POLL_SECONDS, SECRET_BYTES};
use crate::person_login::models::{LoginFlow, PersonClient, PersonCredential};
use dagnet_cli::person_login::main::open_browser::open_browser;

pub(crate) async fn login(
    program: &str,
    client: &PersonClient,
    no_browser: bool,
    report: &impl Fn(&str),
) -> Result<PersonCredential, std::io::Error> {
    let (_, response) = exchange(program, client, (no_browser, None), report).await?;
    response
        .json()
        .await
        .map_err(|_| std::io::Error::other("server returned an invalid CLI credential"))
}

pub(crate) async fn exchange(
    program: &str,
    client: &PersonClient,
    (no_browser, checkout): (bool, Option<serde_json::Value>),
    report: &impl Fn(&str),
) -> Result<(String, reqwest::Response), std::io::Error> {
    let publishing = checkout.is_some();
    let (route, fragment, command) = if publishing {
        ("/publication", "publish:", "publish")
    } else {
        ("", "", "login")
    };
    let mut bytes = [0_u8; SECRET_BYTES];
    getrandom::fill(&mut bytes)
        .map_err(|_| std::io::Error::other("could not generate a secure CLI exchange secret"))?;
    let mut secret = String::new();
    for byte in bytes {
        write!(secret, "{byte:02x}").map_err(std::io::Error::other)?;
    }
    let mut body = checkout.unwrap_or_else(|| json!({}));
    body["client_hash"] = json!(sha256_hex(secret.as_bytes()));
    let response = client
        .client
        .post(format!("{}/api/auth/cli{route}/start", client.origin))
        .json(&body)
        .send()
        .await
        .map_err(|_| {
            let scheme = if client.origin.starts_with("http://") {
                "HTTP"
            } else {
                "HTTPS"
            };
            std::io::Error::other(format!(
                "server not reachable over {scheme}; check the address and connection"
            ))
        })?;
    if response.status() == reqwest::StatusCode::NOT_FOUND && keys_only(client).await {
        return Err(std::io::Error::other(
            "this server has no sign-in for people: scripts call it with a service account key",
        ));
    }
    if publishing && response.status() == reqwest::StatusCode::PAYLOAD_TOO_LARGE {
        return Err(std::io::Error::other(
            "The publication approval request is too large. Commit the changes you intend to publish or ignore generated files, then publish again.",
        ));
    }
    if client.origin.starts_with("http://")
        && response
            .headers()
            .get(HTTP_LOGIN_HEADER)
            .is_none_or(|value| value != HTTP_LOGIN_ALLOWED)
    {
        return Err(std::io::Error::other(
            "this server does not allow plain-HTTP sign-in",
        ));
    }
    if !response.status().is_success() {
        return Err(std::io::Error::other(
            "server rejected CLI sign-in; check its authentication configuration or wait before retrying",
        ));
    }
    let flow: LoginFlow = response
        .json()
        .await
        .map_err(|_| std::io::Error::other("server returned an invalid CLI handoff"))?;
    let (id, code) = flow
        .browser_code
        .split_once('.')
        .ok_or_else(|| std::io::Error::other("server returned an invalid CLI handoff"))?;
    let id = uuid::Uuid::parse_str(id)
        .map_err(|_| std::io::Error::other("server returned an invalid CLI handoff"))?;
    if code.len() != SECRET_BYTES * 2 || !code.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(std::io::Error::other(
            "server returned an invalid CLI handoff",
        ));
    }
    let url = format!(
        "{}{CLI_LOGIN_PAGE}#{fragment}{}",
        client.origin, flow.browser_code
    );
    report(&format!(
        "Open {url}\nVerification code: {}\nWaiting for browser authorization…\n",
        code[..8].to_ascii_uppercase()
    ));
    if !no_browser && desktop() && !open_browser(&url) {
        report("Could not open a browser automatically. Open the URL above manually.\n");
    }
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(LOGIN_SECONDS) && Utc::now() < flow.expires_at {
        let response = client
            .client
            .post(format!("{}/api/auth/cli{route}/claim", client.origin))
            .json(&json!({"flow_id":id,"client_secret":secret}))
            .send()
            .await
            .map_err(|_| {
                std::io::Error::other(format!(
                    "could not complete CLI authorization; start {program} {command} again"
                ))
            })?;
        match response.status() {
            reqwest::StatusCode::ACCEPTED => {
                tokio::time::sleep(Duration::from_secs(POLL_SECONDS)).await
            }
            reqwest::StatusCode::OK if !publishing => return Ok((secret, response)),
            reqwest::StatusCode::NO_CONTENT if publishing => return Ok((secret, response)),
            _ => {
                return Err(std::io::Error::other(format!(
                    "CLI authorization was cancelled, expired or is unavailable; start {program} {command} again"
                )));
            }
        }
    }
    Err(std::io::Error::other(format!(
        "CLI authorization expired; start {program} {command} again"
    )))
}

fn desktop() -> bool {
    let present = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    !["SSH_CLIENT", "SSH_CONNECTION", "SSH_TTY"]
        .into_iter()
        .any(present)
        && (cfg!(any(windows, target_os = "macos"))
            || present("DISPLAY")
            || present("WAYLAND_DISPLAY"))
}

/// Whether the server answers that only service account keys call it.
async fn keys_only(client: &PersonClient) -> bool {
    let Ok(response) = client
        .client
        .get(format!("{}/api/auth/login-mode", client.origin))
        .send()
        .await
    else {
        return false;
    };
    let answer: serde_json::Value = response.json().await.unwrap_or_default();
    answer["login_mode"] == KEYS_ONLY_MODE
}
