//! A published job group of two jobs, and its members ended as their worker reports them.

use chrono::{Duration, Utc};
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_server::runs::models::RunOutcome;
use dagnet_server::scheduler::models::AssetClaim;
use dagnet_store::store::models::ControlStore;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Two jobs, the second checking what the first builds, and a group of both on a schedule; `group` replaces the group's declaration.
pub(crate) fn graph(group: &Value) -> Value {
    json!({"Ok":{
        "nodes":[{"id":"asset:orders","kind":"asset"},{"id":"asset:returns","kind":"asset"},{"id":"check:counted","kind":"check"}],
        "edges":[{"from_id":"asset:orders","to_id":"check:counted"}],
        "jobs":{
            "orders_only_job":{"description":"Build orders and returns","selection":["asset:orders","asset:returns"]},
            "counted_job":{"description":"Check orders","selection":["check:counted"]}
        },
        "job_groups":{"nightly_job_group":group},
        "schedules":{"nightly_job_group":{"description":"Nightly", "job_key":"nightly_job_group",
            "starts_at":Utc::now()-Duration::minutes(2),
            "schedule":{"kind":"cron","expression":"* * * * *","timezone":"UTC"}}}
    }})
}

/// End claimed `claim` with each of its nodes as `nodes` says, failed when one failed, as the lease holder watching its worker reports it.
pub(crate) async fn end(
    session: (&ControlStore, &SchedulerLease),
    claim: &AssetClaim,
    nodes: &[(&str, RunOutcome)],
) {
    let nodes: BTreeMap<String, RunOutcome> = nodes
        .iter()
        .map(|(key, outcome)| ((*key).to_owned(), *outcome))
        .collect();
    let failed = nodes.values().any(|outcome| *outcome == RunOutcome::Failed);
    let outcome = [RunOutcome::Success, RunOutcome::Failed][usize::from(failed)];
    claim
        .progress(session, None, "", &BTreeMap::new())
        .await
        .expect("start the run");
    claim
        .progress(session, Some(outcome), "", &nodes)
        .await
        .expect("end the run");
}
