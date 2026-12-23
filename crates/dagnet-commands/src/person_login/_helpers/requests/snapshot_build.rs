//! The run request `build --snapshot` sends, and the server's answer to it.
use crate::argv::main::{text::text, texts::texts};
use crate::argv::models::Namespace;
use crate::person_login::constants::JOB_SELECTOR;
use crate::person_login::main::authorized::authorized;
use crate::person_login::main::rejection::rejection;
use crate::person_login::models::{LoginHost, PersonClient, PersonCredential, RunScope};
use serde_json::{Value, json};
use std::io::Error;
use uuid::Uuid;

/// The request for the one job `namespace` selects with `job:<key>`, narrowed by its other selectors, on its snapshot.
pub(crate) fn job_request(
    namespace: &Namespace,
    (scope, run_id): (&RunScope, Uuid),
) -> Result<Value, String> {
    let snapshot = text(namespace, "snapshot").unwrap_or_default();
    let tokens: Vec<String> = texts(namespace, "select")
        .unwrap_or_default()
        .iter()
        .flat_map(|selector| {
            selector
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    let (jobs, select): (Vec<String>, Vec<String>) = tokens
        .into_iter()
        .partition(|token| token.starts_with(JOB_SELECTOR));
    let [job] = jobs.as_slice() else {
        return Err(format!(
            "--snapshot runs one published job; select it with {JOB_SELECTOR}<name>"
        ));
    };
    Ok(json!({
        "run_id": run_id,
        "location_id": scope.location,
        "target": scope.target,
        "job_key": &job[JOB_SELECTOR.len()..],
        "reason": format!("dgn build --snapshot {snapshot}"),
        "priority": 0,
        "select": select,
        "exclude": texts(namespace, "exclude").unwrap_or_default(),
        "snapshot": snapshot,
    }))
}

/// Post `request` to the server's run route; whether it queued a run now.
pub(crate) async fn post_job_run(
    host: LoginHost,
    (client, credential): (&PersonClient, Option<&PersonCredential>),
    request: &Value,
) -> Result<Uuid, Error> {
    let path = "/api/control/runs";
    let posted = match credential {
        Some(credential) => authorized(client, reqwest::Method::POST, path, credential)?,
        None => client.client.post(format!("{}{path}", client.origin)),
    };
    let response = posted
        .json(request)
        .send()
        .await
        .map_err(|_| Error::other("could not reach the server to request the run"))?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err(Error::other(format!(
            "the server runs snapshots only for a signed-in person; set {} or run {} login",
            host.key_env, host.program
        )));
    }
    if !response.status().is_success() {
        return Err(rejection(host.program, response, "Run request").await);
    }
    let answer: Value = response
        .json()
        .await
        .map_err(|_| Error::other("the server's answer to the run request is invalid"))?;
    serde_json::from_value(answer["run_id"].clone())
        .map_err(|_| Error::other("the server's answer to the run request names no run"))
}
