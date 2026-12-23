//! `build --snapshot <name>` asks the control server to run a job of that published snapshot instead of building the checkout.
use crate::argv::main::{flag::flag, text::text};
use crate::argv::models::{Namespace, Stream};
use crate::person_login::_helpers::reads::arguments::run_scope;
use crate::person_login::_helpers::requests::snapshot_build::{job_request, post_job_run};
use crate::person_login::_helpers::session::with_optional_session::with_optional_session;
use crate::person_login::constants::BUILD_COMMAND;
use crate::person_login::models::LoginHost;
use crate::terminal::main::write_output::write_output;
use uuid::Uuid;

/// The exit code of `build --snapshot`; `None` for any other command.
pub fn run_snapshot_build(host: LoginHost, namespace: &Namespace) -> Option<i32> {
    if text(namespace, "command").as_deref() != Some(BUILD_COMMAND) {
        return None;
    }
    let snapshot = text(namespace, "snapshot")?;
    let program = host.program;
    let run_id = Uuid::now_v7();
    let request = run_scope(namespace)
        .and_then(|scope| job_request(namespace, (&scope, run_id)).map(|request| (scope, request)));
    let (scope, request) = match request {
        Ok(found) => found,
        Err(message) => {
            drop(write_output(&[(
                Stream::Stderr,
                &format!("{program} build: {message}\n"),
            )]));
            return Some(2);
        }
    };
    drop(write_output(&[(
        Stream::Stderr,
        &format!("Requesting a run of snapshot {snapshot}...\n"),
    )]));
    let queued = with_optional_session(
        host,
        (&scope.server, scope.ca.as_deref(), scope.allow_http_login),
        async |client, credential| post_job_run(host, (client, credential), &request).await,
    );
    let job = request["job_key"].as_str().unwrap_or_default();
    let (stream, line) = match queued {
        Ok(serving) if flag(namespace, "json") => (
            Stream::Stdout,
            format!(
                "{}\n",
                serde_json::json!({"run_id": serving, "joined": serving != run_id, "snapshot": snapshot, "job_key": job})
            ),
        ),
        Ok(serving) if serving != run_id => (
            Stream::Stdout,
            format!("Joined run {serving} of job {job}, already waiting on snapshot {snapshot}.\n"),
        ),
        Ok(_) => (
            Stream::Stdout,
            format!("Queued run {run_id} of job {job} on snapshot {snapshot}.\n"),
        ),
        Err(error) => (Stream::Stderr, format!("{program} build: {error}\n")),
    };
    drop(write_output(&[(stream, &line)]));
    Some(i32::from(stream == Stream::Stderr))
}
