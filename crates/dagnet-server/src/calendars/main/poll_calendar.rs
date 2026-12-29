use crate::calendars::models::CalendarRequest;
use crate::platform::main::maintenance::location_heartbeat::location_heartbeat;
use crate::sensors::models::SensorHeartbeat;
use dagnet_store::{
    snapshots::main::default_source::default_source,
    store::{
        errors::ControlError,
        main::{begin::begin, commit::commit, query_records::query_records},
        models::{ControlStore, Parameter as P, TransactionMode},
    },
};
use serde_json::{Value, json};
use uuid::Uuid;

/// Polling this versioned endpoint advertises support independently of sensor heartbeats.
pub async fn poll_calendar(
    store: &ControlStore,
    (location, target): (Uuid, &str),
    session: Uuid,
) -> Result<Option<Value>, ControlError> {
    let report = SensorHeartbeat {
        session_id: Uuid::new_v5(
            &session,
            format!("calendar-renewal-v1:{location}:{target}").as_bytes(),
        ),
        event_id: Uuid::now_v7(),
        target: target.into(),
        calendar_renewal: true,
    };
    location_heartbeat(store, location, &report, || None).await?;
    let tx = begin(store, TransactionMode::Read).await?;
    let now = tx.now;
    let (tx, rows) = query_records::<crate::calendars::models::Pending>(
        tx,
        "SELECT q.request_json, q.attempt \
             FROM {prefix}calendar_requests q \
             JOIN {prefix}current_snapshots c ON c.snapshot_id=q.snapshot_id AND c.location_id=q.location_id AND c.target=q.target \
             WHERE q.location_id=$1 AND q.target=$2 AND q.expires_at>$3 \
             AND NOT EXISTS (SELECT 1 \
             FROM {prefix}calendar_results r \
             WHERE r.request_id=q.request_id) \
             ORDER BY q.expires_at, q.request_id LIMIT 1",
        vec![
            P::Id(location),
            P::Text(target.into()),
            P::Time(now),
        ],
    )
    .await?;
    commit(tx).await?;
    let Some(pending) = rows.into_iter().next() else {
        return Ok(None);
    };
    let request: CalendarRequest = pending.request_json;
    let source = default_source(store, (location, target, request.snapshot_id)).await?;
    Ok(Some(json!({"request":request,"source":source})))
}
