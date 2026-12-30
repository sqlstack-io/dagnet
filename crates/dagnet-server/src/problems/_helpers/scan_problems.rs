//! Live problem queries over every target; callers decide who may see each target's.

use chrono::TimeDelta;

use crate::acknowledgements::types::AcknowledgementHost;
use crate::events::main::recent_servers::recent_servers;
use crate::health::constants::LOCATION_SILENCE_SECONDS;
use crate::location_health::models::ProblemFact;
use crate::location_health::types::HealthFact;
use crate::problems::_helpers::location_problems::location_problems;
use crate::problems::_helpers::problem_targets::tiered;
use crate::problems::main::failing_locations::failing_locations;
use crate::problems::models::ProblemScan;
use crate::problems::types::ProblemHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};

/// The scheduler lease, recent servers, silent and failing locations, and every target's other problems, in one read.
pub(crate) async fn scan_problems<A: AcknowledgementHost, H: ProblemHost>(
    store: &ControlStore,
    host: &H,
) -> Result<ProblemScan<H::State, H::Problems>, ControlError> {
    let transaction = begin(store, TransactionMode::Read).await?;
    let now = transaction.now;
    let (transaction, leases) = query(
        transaction,
        "SELECT holder, epoch, expires_at FROM {prefix}scheduler_lease WHERE name='scheduler'",
        vec![],
    )
    .await?;
    let (transaction, locations) = query(
        transaction,
        "SELECT i.location_id, l.name AS location_name, i.target, MAX(i.last_seen_at) AS last_seen_at \
         FROM {prefix}location_instances i JOIN {prefix}locations l ON l.location_id=i.location_id \
         WHERE l.archived_at IS NULL GROUP BY i.location_id,l.name,i.target \
         HAVING MAX(i.last_seen_at)<$1 ORDER BY i.location_id,i.target",
        vec![Parameter::Time(now - TimeDelta::seconds(LOCATION_SILENCE_SECONDS))],
    )
    .await?;
    let (transaction, servers) =
        recent_servers::<A::LocationState, A::RunFailure>(transaction).await?;
    let (transaction, (failing, live)) = failing_locations::<H>(transaction).await?;
    let (transaction, scoped) = location_problems::<A, H>(transaction, host, (None, &live)).await?;
    let dates = if transaction.is_postgres() {
        "a.checkpoint_json #>> '{renewal,evaluated_through}' AS evaluated_through, \
         a.checkpoint_json #>> '{definition,schedule,times,-1}' AS horizon_end"
    } else {
        "json_extract(a.checkpoint_json,'$.renewal.evaluated_through') AS evaluated_through, \
         json_extract(a.checkpoint_json,'$.definition.schedule.times[#-1]') AS horizon_end"
    };
    let publications = if transaction.is_postgres() {
        "to_regclass('{prefix}publications') IS NOT NULL"
    } else {
        "EXISTS (SELECT 1 FROM sqlite_schema WHERE type='table' AND name='{prefix}publications')"
    };
    let (transaction, active) = query(
        transaction,
        &format!(
            "SELECT CASE WHEN {publications} THEN 1 ELSE 0 END AS uploaded \
                  FROM {{prefix}}calendar_results WHERE acceptance IS NOT NULL LIMIT 1"
        ),
        vec![],
    )
    .await?;
    let (transaction, calendar_renewals) = if let Some(row) = active.first() {
        let (generation, join) = if row["uploaded"] == 1 {
            (
                "COALESCE(p.generation,v.generation)",
                "LEFT JOIN {prefix}publications p ON p.snapshot_id=t.snapshot_id",
            )
        } else {
            ("v.generation", "")
        };
        dagnet_store::store::main::query_records::query_records(
        transaction,
        &format!("SELECT t.trigger_id,t.name,t.location_id,l.name AS location_name,t.target,{generation} AS generation, \
          s.next_due_at,a.refresh_at,{dates},f.failure,f.retry_at, \
          CASE WHEN f.request_id IS NULL THEN q.requested_at END AS pending_since, \
          (SELECT MAX(i.last_seen_at) FROM {{prefix}}location_instances i WHERE i.location_id=t.location_id \
           AND i.target=t.target AND i.last_seen_at>=$1 AND CAST(i.health_json->>'calendar_renewal' AS TEXT) IN ('1','true')) AS recent_heartbeat, \
          (SELECT MAX(r.completed_at) FROM {{prefix}}calendar_results r WHERE r.trigger_id=t.trigger_id \
           AND r.snapshot_id=t.snapshot_id AND r.acceptance IS NOT NULL AND r.outcome='renewed') AS renewed_at \
          FROM {{prefix}}triggers t JOIN {{prefix}}trigger_state s ON s.trigger_id=t.trigger_id \
          JOIN {{prefix}}locations l ON l.location_id=t.location_id AND l.archived_at IS NULL \
          JOIN {{prefix}}snapshots v ON v.snapshot_id=t.snapshot_id \
          {join} \
          JOIN {{prefix}}calendar_results a ON a.request_id=(SELECT r.request_id FROM {{prefix}}calendar_results r \
           WHERE r.trigger_id=t.trigger_id AND r.snapshot_id=t.snapshot_id AND r.acceptance IS NOT NULL \
           ORDER BY r.acceptance DESC LIMIT 1) \
          LEFT JOIN {{prefix}}calendar_requests q ON q.request_id=(SELECT b.request_id FROM {{prefix}}calendar_requests b \
           WHERE b.trigger_id=t.trigger_id AND b.activation=a.activation AND b.refresh_at=a.refresh_at \
           ORDER BY b.attempt DESC LIMIT 1) \
          LEFT JOIN {{prefix}}calendar_results f ON f.request_id=q.request_id \
          WHERE t.removed_in_snapshot_id IS NULL AND s.status='running' ORDER BY l.name,t.target,t.name"),
        vec![Parameter::Time(now - TimeDelta::seconds(LOCATION_SILENCE_SECONDS))],
    ).await?
    } else {
        (transaction, Vec::new())
    };
    commit(transaction).await?;
    let silent = H::Fact::from(ProblemFact::NotCheckingIn).problem_tier();
    Ok(ProblemScan {
        calendar_renewals,
        now,
        lease: leases.into_iter().next().map(decode_row).transpose()?,
        servers,
        broken: locations
            .into_iter()
            .map(|row| decode_row(tiered(row, silent)))
            .collect::<Result<_, _>>()?,
        failing,
        scoped,
    })
}
