use crate::calendars::_helpers::live::{current, fail, restore};
use crate::calendars::constants::PAGE_SIZE;
use crate::calendars::models::{CalendarRequest, Live, Pending};
use crate::changes::models::Change;
use crate::health::constants::LOCATION_SILENCE_SECONDS;
use chrono::Duration;
use dagnet_control::scheduler::{
    main::check_lease::check_lease,
    models::{Schedule, SchedulerLease},
};
use dagnet_store::store::{
    errors::ControlError,
    main::{begin::begin, commit::commit, query::query, query_records::query_records},
    models::{ControlStore, ControlTransaction, LeaseStep, Parameter as P, TransactionMode},
};
use serde_json::json;
use uuid::Uuid;

pub(crate) async fn renew(
    store: &ControlStore,
    lease: &SchedulerLease,
    recover: bool,
) -> Result<(), ControlError> {
    let mut after = None;
    let mut held = lease.clone();
    loop {
        let tx = begin(store, TransactionMode::Read).await?;
        let now = tx.now;
        let (tx, rows) = query(
            tx,
            "SELECT t.trigger_id \
                 FROM {prefix}triggers t \
                 JOIN {prefix}trigger_state s ON s.trigger_id=t.trigger_id \
                 JOIN {prefix}locations l ON l.location_id=t.location_id AND l.archived_at IS NULL \
                 JOIN {prefix}calendar_results r ON r.request_id=(SELECT a.request_id \
                 FROM {prefix}calendar_results a \
                 WHERE a.trigger_id=t.trigger_id AND a.snapshot_id=t.snapshot_id AND a.acceptance IS NOT NULL \
                 ORDER BY a.acceptance DESC LIMIT 1) \
                 LEFT JOIN {prefix}calendar_requests q ON q.request_id=(SELECT b.request_id \
                 FROM {prefix}calendar_requests b \
                 WHERE b.trigger_id=t.trigger_id AND b.activation=r.activation AND b.refresh_at=r.refresh_at \
                 ORDER BY b.attempt DESC LIMIT 1) \
                 LEFT JOIN {prefix}calendar_results f ON f.request_id=q.request_id \
                 WHERE t.removed_in_snapshot_id IS NULL AND (t.trigger_id>$3 OR $3 IS NULL) AND ($1 OR (r.refresh_at<=$2 AND ((q.request_id IS NOT NULL AND f.request_id IS NULL AND q.expires_at<=$2) OR (s.status='running' AND (q.request_id IS NULL OR f.retry_at<=$2))))) \
                 ORDER BY t.trigger_id LIMIT $4",
            vec![
                P::Boolean(recover),
                P::Time(now),
                P::OptionalId(after),
                P::Integer(i64::from(PAGE_SIZE)),
            ],
        )
        .await?;
        commit(tx).await?;
        if rows.is_empty() {
            return Ok(());
        }
        let full = rows.len() == PAGE_SIZE as usize;
        for row in rows {
            let id = serde_json::from_value(row["trigger_id"].clone())
                .map_err(|error| ControlError::Invalid(error.to_string()))?;
            reconcile(store, &held, (id, recover)).await?;
            after = Some(id);
        }
        if !recover || !full {
            return Ok(());
        }
        held = dagnet_control::scheduler::main::renew_lease::renew_lease(store, &held).await?;
    }
}

async fn reconcile(
    store: &ControlStore,
    lease: &SchedulerLease,
    (id, recover): (Uuid, bool),
) -> Result<(), ControlError> {
    let tx = begin(store, TransactionMode::Write).await?;
    let step = LeaseStep {
        name: "renewing calendars",
        run_id: None,
    };
    let tx = check_lease(tx, lease, step).await?;
    let (mut tx, live) = current(tx, id).await?;
    if let Some(live) = live {
        if recover {
            tx = restore(tx, &live).await?;
        }
        tx = offer(tx, live).await?;
    }
    commit(check_lease(tx, lease, step).await?).await
}

async fn offer(tx: ControlTransaction, live: Live) -> Result<ControlTransaction, ControlError> {
    let now = tx.now;
    let cp = live.checkpoint_json;
    let Schedule::Calendar { refresh_at, .. } = cp.definition.schedule else {
        return Ok(tx);
    };
    if refresh_at > now {
        return Ok(tx);
    }
    let (tx, mut rows) = query_records::<Pending>(
        tx,
        "SELECT q.request_json, q.attempt, r.outcome, r.retry_at \
             FROM {prefix}calendar_requests q \
             LEFT JOIN {prefix}calendar_results r ON r.request_id=q.request_id \
             WHERE q.trigger_id=$1 AND q.activation=$2 AND q.refresh_at=$3 \
             ORDER BY q.attempt DESC LIMIT 1",
        vec![
            P::Id(live.trigger_id),
            P::Id(live.activation),
            P::Time(refresh_at),
        ],
    )
    .await?;
    let mut attempt = 1;
    if let Some(previous) = rows.pop() {
        if previous.outcome.is_none() {
            return if previous.request_json.expires_at <= now {
                fail(tx, &previous, "expired").await
            } else {
                Ok(tx)
            };
        }
        if previous.retry_at.is_none_or(|retry| retry > now) {
            return Ok(tx);
        }
        attempt = previous.attempt + 1;
    }
    if live.status_override.unwrap_or(cp.definition.default_status)
        != crate::scheduler::models::TriggerStatus::Running
    {
        return Ok(tx);
    }
    let start = cp.renewal.evaluated_through;
    let end = start
        .max(now)
        .checked_add_signed(Duration::seconds(i64::from(cp.renewal.horizon_seconds)))
        .ok_or_else(|| ControlError::Invalid("Calendar horizon out of range".into()))?;
    let request_id = Uuid::new_v5(
        &live.activation,
        format!("{refresh_at}:{attempt}").as_bytes(),
    );
    let request = CalendarRequest {
        request_id,
        trigger_id: live.trigger_id,
        snapshot_id: live.snapshot_id,
        activation: live.activation,
        manifest_digest: cp.manifest_digest,
        environment_hash: live.environment_hash,
        callback: cp.renewal.callback,
        refresh_at,
        start,
        end,
        expires_at: now + Duration::seconds(120),
    };
    let (mut tx, _) = query(
        tx,
        "INSERT INTO {prefix}calendar_requests(request_id, location_id, target, snapshot_id, trigger_id, activation, refresh_at, attempt, requested_at, expires_at, request_json) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        vec![
            P::Id(request_id),
            P::Id(live.location_id),
            P::Text(live.target.clone()),
            P::Id(live.snapshot_id),
            P::Id(live.trigger_id),
            P::Id(live.activation),
            P::Time(refresh_at),
            P::Integer(attempt),
            P::Time(now),
            P::Time(request.expires_at),
            P::Json(json!(request)),
        ],
    )
    .await?;
    tx.changes.insert(Change::Trigger(live.trigger_id));
    let (tx, instances) = query(
        tx,
        "SELECT health_json \
             FROM {prefix}location_instances \
             WHERE location_id=$1 AND target=$2 AND last_seen_at>=$3",
        vec![
            P::Id(live.location_id),
            P::Text(live.target),
            P::Time(now - Duration::seconds(LOCATION_SILENCE_SECONDS)),
        ],
    )
    .await?;
    if !instances.is_empty()
        && !instances
            .iter()
            .any(|row| row["health_json"]["calendar_renewal"] == true)
    {
        return fail(
            tx,
            &Pending {
                request_json: request,
                attempt,
                outcome: None,
                retry_at: None,
            },
            "unsupported",
        )
        .await;
    }
    Ok(tx)
}
