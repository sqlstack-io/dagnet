//! A finished run goes with every row that names it, once no other run names it as its parent or the run it retried and its output store files are gone.

use chrono::TimeDelta;
use uuid::Uuid;

use crate::platform::constants::RETAINED_RUN_PAGE;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// Finished runs past the cutoff that are leaves of their family, oldest first. A group's root is the top of its members' `parent_run_id` chain, so it stays while any member does.
const EXPIRED_RUNS: &str = "SELECT r.run_id FROM {prefix}runs r WHERE r.ended_at<$1 \
    AND NOT EXISTS (SELECT 1 FROM {prefix}runs k WHERE k.parent_run_id=r.run_id) \
    AND NOT EXISTS (SELECT 1 FROM {prefix}runs k WHERE k.rerun_of_run_id=r.run_id) \
    AND NOT EXISTS (SELECT 1 FROM {prefix}run_output o WHERE o.run_id=r.run_id) \
    ORDER BY r.ended_at, r.run_id LIMIT $2";

/// The run core's rows that name a run, deleted before the host's and the run's nodes.
const RUN_ROWS: [&str; 6] = [
    "{prefix}run_requests",
    "{prefix}run_node_logs",
    "{prefix}write_claim_waits",
    "{prefix}write_claims",
    "{prefix}concurrency_slots",
    "{prefix}access_tokens",
];

/// Deletes one page of expired runs, with the rows in `host_tables` that name them, and returns how many went.
pub(crate) async fn delete_expired_runs(
    transaction: ControlTransaction,
    (days, host_tables): (u16, &[&str]),
) -> Result<(ControlTransaction, usize), ControlError> {
    let cutoff = transaction.now - TimeDelta::days(i64::from(days));
    let (mut transaction, rows) = query(
        transaction,
        EXPIRED_RUNS,
        vec![
            Parameter::Time(cutoff),
            Parameter::Integer(RETAINED_RUN_PAGE),
        ],
    )
    .await?;
    let runs: Vec<Uuid> = rows
        .iter()
        .filter_map(|row| row.get("run_id")?.as_str())
        .map(Uuid::parse_str)
        .collect::<Result<_, _>>()
        .map_err(|error| ControlError::Invalid(error.to_string()))?;
    if runs.is_empty() {
        return Ok((transaction, 0));
    }
    let listed = Parameter::placeholders(1..=runs.len());
    let ids = || runs.iter().copied().map(Parameter::Id).collect::<Vec<_>>();
    for table in RUN_ROWS
        .iter()
        .chain(host_tables)
        .chain(&["{prefix}run_nodes"])
    {
        (transaction, _) = query(
            transaction,
            &format!("DELETE FROM {table} WHERE run_id IN ({listed})"),
            ids(),
        )
        .await?;
    }
    (transaction, _) = query(
        transaction,
        &format!("DELETE FROM {{event_log}} WHERE producer='scheduler' AND run_id IN ({listed})"),
        runs.iter()
            .map(|run| Parameter::Text(run.to_string()))
            .collect(),
    )
    .await?;
    (transaction, _) = query(
        transaction,
        &format!("DELETE FROM {{prefix}}runs WHERE run_id IN ({listed})"),
        ids(),
    )
    .await?;
    Ok((transaction, runs.len()))
}
