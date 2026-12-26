use chrono::{DateTime, TimeDelta, Utc};
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};
use serde_json::{Value, json};
use uuid::Uuid;

/// One delivery report a location sent `minutes_ago` minutes before the read.
pub(crate) struct SentReport {
    pub(crate) location_id: Uuid,
    pub(crate) target: &'static str,
    pub(crate) minutes_ago: i64,
    pub(crate) health: Value,
}

/// A location named `name`, archived when `archived`.
pub(crate) async fn add_location(store: &ControlStore, (name, archived): (&str, bool)) -> Uuid {
    let location_id = Uuid::now_v7();
    let now: DateTime<Utc> = Utc::now();
    let transaction = begin(store, TransactionMode::Write).await.expect("begin");
    let (transaction, _) = query(
        transaction,
        "INSERT INTO {prefix}locations (location_id, name, created_by, created_at, archived_at) \
         VALUES ($1, $2, 'tester', $3, $4)",
        vec![
            Parameter::Id(location_id),
            Parameter::Text(name.to_owned()),
            Parameter::Time(now),
            Parameter::OptionalTime(archived.then_some(now)),
        ],
    )
    .await
    .expect("location");
    commit(transaction).await.expect("commit");
    location_id
}

/// Store each report as the location health event its location sent, in the order given.
pub(crate) async fn send_reports(store: &ControlStore, reports: &[SentReport]) {
    let now: DateTime<Utc> = Utc::now();
    let mut transaction = begin(store, TransactionMode::Write).await.expect("begin");
    for report in reports {
        let occurred_at = now - TimeDelta::minutes(report.minutes_ago);
        let payload = json!({
            "location_id": report.location_id,
            "report": {"target": report.target, "health": report.health},
        });
        (transaction, _) = query(
            transaction,
            "INSERT INTO {prefix}lifecycle_event_log (event_id, schema_version, producer, event_type, \
             occurred_at, received_at, invocation_id, payload_json, content_digest) \
             VALUES ($1, 1, 'location', 'location_health', $2, $2, $3, $4, 'x')",
            vec![
                Parameter::Text(Uuid::now_v7().to_string()),
                Parameter::Time(occurred_at),
                Parameter::Text(format!(
                    "location/{}/{}",
                    report.location_id,
                    occurred_at.date_naive()
                )),
                Parameter::Text(payload.to_string()),
            ],
        )
        .await
        .expect("report");
    }
    commit(transaction).await.expect("commit");
}

/// A delivery report that counted `missing` invocations, the oldest of whose runs ended at `oldest`, with `error` when the pass stopped.
pub(crate) fn delivery(missing: u64, oldest: Option<DateTime<Utc>>, error: Option<&str>) -> Value {
    let mut health = json!({"kind": "recall_delivery", "missing": missing, "delivered": 0});
    if let Some(oldest) = oldest {
        health["oldest_missing_at"] = json!(oldest);
    }
    if let Some(error) = error {
        health["error"] = json!(error);
    }
    health
}

/// Store the platform event that retention lost a run of `target` that ended at `ended_at`.
pub(crate) async fn record_lost(
    store: &ControlStore,
    (location_id, target): (Uuid, &str),
    ended_at: DateTime<Utc>,
) {
    let run_id = Uuid::now_v7();
    let payload = json!({"platform": {
        "kind": "recall_run_lost",
        "location_id": location_id,
        "target": target,
        "run_id": run_id,
        "job_key": "orders",
        "ended_at": ended_at,
    }});
    let transaction = begin(store, TransactionMode::Write).await.expect("begin");
    let (transaction, _) = query(
        transaction,
        "INSERT INTO {prefix}lifecycle_event_log (event_id, schema_version, producer, event_type, \
         occurred_at, received_at, invocation_id, payload_json, content_digest) \
         VALUES ($1, 1, 'platform', 'platform_recall_run_lost', $2, $2, 'platform', $3, 'x')",
        vec![
            Parameter::Text(Uuid::now_v7().to_string()),
            Parameter::Time(Utc::now()),
            Parameter::Text(payload.to_string()),
        ],
    )
    .await
    .expect("lost run");
    commit(transaction).await.expect("commit");
}
