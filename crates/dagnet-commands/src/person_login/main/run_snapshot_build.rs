//! `build --snapshot <name>` asks the control server to run a job of that published snapshot instead of building the checkout; `plan --snapshot <name>` asks what that run would build now.
use crate::argv::main::{flag::flag, text::text};
use crate::argv::models::{Namespace, Stream};
use crate::person_login::_helpers::reads::arguments::run_scope;
use crate::person_login::_helpers::requests::snapshot_build::{job_request, post_job};
use crate::person_login::_helpers::session::with_optional_session::with_optional_session;
use crate::person_login::constants::{BUILD_COMMAND, PLAN_COMMAND, RUN_PATH, RUN_PLAN_PATH};
use crate::person_login::models::LoginHost;
use crate::terminal::main::write_output::write_output;
use serde_json::Value;
use uuid::Uuid;

/// The exit code of `build --snapshot` or `plan --snapshot`; `None` for any other command.
pub fn run_snapshot_build(host: LoginHost, namespace: &Namespace) -> Option<i32> {
    let command = text(namespace, "command")?;
    let (path, label) = match command.as_str() {
        BUILD_COMMAND => (RUN_PATH, "Run request"),
        PLAN_COMMAND => (RUN_PLAN_PATH, "Plan request"),
        _ => return None,
    };
    let snapshot = text(namespace, "snapshot")?;
    let program = host.program;
    let run_id = Uuid::now_v7();
    let request = run_scope(namespace).and_then(|scope| {
        job_request(program, namespace, (&scope, run_id)).map(|request| (scope, request))
    });
    let (scope, request) = match request {
        Ok(found) => found,
        Err(message) => {
            drop(write_output(&[(
                Stream::Stderr,
                &format!("{program} {command}: {message}\n"),
            )]));
            return Some(2);
        }
    };
    let asking = if command == PLAN_COMMAND {
        "Planning"
    } else {
        "Requesting"
    };
    drop(write_output(&[(
        Stream::Stderr,
        &format!("{asking} a run of snapshot {snapshot}...\n"),
    )]));
    let answered = with_optional_session(
        host,
        (&scope.server, scope.ca.as_deref(), scope.allow_http_login),
        async |client, credential| {
            post_job(host, (client, credential), (path, label, &request)).await
        },
    );
    let job = request["job_key"].as_str().unwrap_or_default();
    let printed = match answered {
        Ok(answer) if command == PLAN_COMMAND => Ok(planned(namespace, (&snapshot, job), &answer)),
        Ok(answer) => queued(namespace, (&snapshot, job), (run_id, &answer)),
        Err(error) => Err(error.to_string()),
    };
    let (lines, code) = match printed {
        Ok(lines) => (lines, 0),
        Err(error) => (
            vec![(Stream::Stderr, format!("{program} {command}: {error}\n"))],
            1,
        ),
    };
    let lines: Vec<(Stream, &str)> = lines
        .iter()
        .map(|(stream, line)| (*stream, line.as_str()))
        .collect();
    drop(write_output(&lines));
    Some(code)
}

/// What `build --snapshot` prints for the run that serves it: the run it queued, or the waiting run it joined.
fn queued(
    namespace: &Namespace,
    (snapshot, job): (&str, &str),
    (run_id, answer): (Uuid, &Value),
) -> Result<Vec<(Stream, String)>, String> {
    let serving: Uuid = serde_json::from_value(answer["run_id"].clone())
        .map_err(|_| "the server's answer to the run request names no run".to_owned())?;
    let line = if flag(namespace, "json") {
        format!(
            "{}\n",
            serde_json::json!({"run_id": serving, "joined": serving != run_id, "snapshot": snapshot, "job_key": job})
        )
    } else if serving != run_id {
        format!("Joined run {serving} of job {job}, already waiting on snapshot {snapshot}.\n")
    } else {
        format!("Queued run {run_id} of job {job} on snapshot {snapshot}.\n")
    };
    Ok(vec![(Stream::Stdout, line)])
}

/// What `plan --snapshot` prints: the nodes the run would build, and on stderr the generation it would start on and the waiting run a build would join.
fn planned(
    namespace: &Namespace,
    (snapshot, job): (&str, &str),
    answer: &Value,
) -> Vec<(Stream, String)> {
    if flag(namespace, "json") {
        let mut plan = answer.clone();
        plan["snapshot"] = snapshot.into();
        plan["job_key"] = job.into();
        return vec![(Stream::Stdout, format!("{plan}\n"))];
    }
    let generation = answer["generation"]
        .as_i64()
        .map_or_else(String::new, |generation| {
            format!(", generation {generation}")
        });
    let mut lines = vec![(
        Stream::Stderr,
        format!("Job {job} on snapshot {snapshot}{generation} would build:\n"),
    )];
    let unplaceable: std::collections::HashSet<_> = answer["unplaceable"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    for node in answer["selection"].as_array().into_iter().flatten() {
        let key = node.as_str().unwrap_or_default();
        if let Some(inputs) = answer["inputs"][key].as_object() {
            for (parent, binding) in inputs {
                if binding == "outside" {
                    lines.push((Stream::Stderr, format!("{key}: {parent} is outside the selection. Its version is checked at run start.\n")));
                }
            }
        }
        if let Some(reason) = answer["reuse"][key]["reason"].as_str() {
            let estimate = &answer["reuse"][key];
            let message = match (
                estimate["outcome"].as_str(),
                estimate["source_run_id"].as_str(),
            ) {
                (Some("likely_reuse"), Some(id)) => format!("Likely reuse from run {id}"),
                (Some("likely_rebuild"), Some(id)) => {
                    format!("Likely rebuild: {reason} since run {id}")
                }
                (Some("build"), _) => format!("Build: {reason}"),
                _ => format!("Unknown until run: {reason}"),
            };
            lines.push((Stream::Stderr, format!("{key}: {message}\n")));
        }
        let request = answer["resources"]
            .get(key)
            .map_or_else(String::new, |value| format!("  {value}"));
        lines.push((Stream::Stdout, format!("{key}{request}\n")));
        if let Some(change) = answer["resource_overrides"].get(key) {
            lines.push((
                Stream::Stdout,
                format!("  {} -> {}\n", change["before"], change["after"]),
            ));
            for outcome in ["applied", "skipped"] {
                for item in change[outcome].as_array().into_iter().flatten() {
                    lines.push((
                        Stream::Stdout,
                        format!("  {outcome} {}: {}\n", item["value"], item["reason"]),
                    ));
                }
            }
        }
        if unplaceable.contains(key) {
            if let Some(reason) = answer["unplaceable_reasons"][key].as_str() {
                lines.push((Stream::Stderr, format!("{key}: {reason}\n")));
                continue;
            }
            let hint = if answer["resources"][key]["gpu"]
                .as_f64()
                .is_some_and(|gpu| gpu != gpu.trunc())
            {
                " Fractional GPUs require sharing. If a worker has a GPU that cannot be shared, request gpu=1."
            } else {
                ""
            };
            lines.push((
                Stream::Stderr,
                format!("{key}: No single worker can meet this request.{hint}\n"),
            ));
        }
    }
    if let Some(reasons) = answer["unplaceable_reasons"].as_object() {
        for (key, reason) in reasons {
            if key.starts_with("job:")
                && let Some(message) = reason.as_str()
            {
                lines.push((Stream::Stderr, format!("{message}\n")));
            }
        }
    }
    if let Some(joins) = answer["joins"].as_str() {
        lines.push((
            Stream::Stderr,
            format!("A build now joins run {joins}, already waiting.\n"),
        ));
    }
    lines
}
