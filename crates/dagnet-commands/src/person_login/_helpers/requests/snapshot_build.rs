//! The run request `build --snapshot` and `plan --snapshot` send, and the server's answer to it.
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
    program: &str,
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
    let mut request = json!({
        "run_id": run_id,
        "location_id": scope.location,
        "target": scope.target,
        "job_key": &job[JOB_SELECTOR.len()..],
        "reason": format!(
            "dgn {} --snapshot {snapshot}",
            text(namespace, "command").unwrap_or_default()
        ),
        "priority": 0,
        "select": select,
        "exclude": texts(namespace, "exclude").unwrap_or_default(),
        "snapshot": snapshot,
    });
    if program == crate::person_login::constants::DGN {
        if let Some(values) = crate::argv::main::texts::texts(namespace, "resources")
            && !values.is_empty()
        {
            request["resource_overrides"] = serde_json::json!(values);
        }
        if namespace.get("job_settings") == Some(&crate::argv::models::Value::Bool(false)) {
            request["no_job_settings"] = true.into();
        }
    }
    Ok(request)
}

/// Post `request` to the server's run route `path`, which queues the run or plans it as `label` says, and return the server's answer.
pub(crate) async fn post_job(
    host: LoginHost,
    (client, credential): (&PersonClient, Option<&PersonCredential>),
    (path, label, request): (&str, &str, &Value),
) -> Result<Value, Error> {
    let posted = match credential {
        Some(credential) => authorized(client, reqwest::Method::POST, path, credential)?,
        None => client.client.post(format!("{}{path}", client.origin)),
    };
    let response = posted.json(request).send().await.map_err(|_| {
        Error::other(format!(
            "could not reach the server for the {}",
            label.to_lowercase()
        ))
    })?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err(Error::other(format!(
            "the server runs snapshots only for a signed-in person; set {} or run {} login",
            host.key_env, host.program
        )));
    }
    if !response.status().is_success() {
        return Err(rejection(host.program, response, label).await);
    }
    response.json().await.map_err(|_| {
        Error::other(format!(
            "the server's answer to the {} is invalid",
            label.to_lowercase()
        ))
    })
}
