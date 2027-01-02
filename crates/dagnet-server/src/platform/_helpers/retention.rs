//! A finished run goes with every row that names it, once no other run names it as its parent or the run it retried, its output store files are gone, and no node's newest outcome on its target is its own.

use chrono::{DateTime, TimeDelta, Utc};
use uuid::Uuid;

use crate::platform::constants::{HEARTBEAT_PAGE, RETAINED_RUN_PAGE};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::{ControlStore, ControlTransaction, LeaseStep, Parameter};

/// Finished runs past the cutoff that are leaves of their family, oldest first. A group's root is the top of its members' `parent_run_id` chain, so it stays while any member does, and a member stays while its group runs. A run that holds a node's newest success or failure on its target stays, because node states and check results are read from it.
const EXPIRED_RUNS: &str = "SELECT r.run_id FROM {prefix}runs r WHERE r.ended_at<$1 \
    {keep_activity} \
    AND NOT EXISTS (SELECT 1 FROM {prefix}runs k WHERE k.parent_run_id=r.run_id) \
    AND NOT EXISTS (SELECT 1 FROM {prefix}runs k WHERE k.rerun_of_run_id=r.run_id) \
    AND NOT EXISTS (SELECT 1 FROM {prefix}run_output o WHERE o.run_id=r.run_id) \
    AND NOT EXISTS (SELECT 1 FROM {prefix}node_resource_leases l WHERE l.run_id=r.run_id) \
    AND NOT EXISTS (SELECT 1 FROM {prefix}runs g WHERE g.run_id=r.root_run_id AND g.ended_at IS NULL) \
    AND NOT EXISTS (SELECT 1 FROM {prefix}run_nodes n WHERE n.run_id=r.run_id \
        AND n.status IN ('success', 'failed') AND n.finished_storage_id = (SELECT MAX(m.finished_storage_id) \
        FROM {prefix}run_nodes m JOIN {prefix}runs q ON q.run_id=m.run_id WHERE q.location_id=r.location_id \
        AND q.target=r.target AND m.node_key=n.node_key AND m.status IN ('success', 'failed'))) \
    ORDER BY r.ended_at, r.run_id LIMIT $2";

/// The run core's rows that name a run, deleted before the host's and the run's nodes.
const RUN_ROWS: [&str; 7] = [
    "{prefix}run_requests",
    "{prefix}run_node_logs",
    "{prefix}node_resource_waits",
    "{prefix}write_claim_waits",
    "{prefix}write_claims",
    "{prefix}concurrency_slots",
    "{prefix}access_tokens",
];

/// Deletes a page of expired runs and their host rows, preserving the latest finish for each live named snapshot in standalone DagNet.
pub(crate) async fn delete_expired_runs(
    transaction: ControlTransaction,
    (days, host_tables): (u16, &[&str]),
) -> Result<(ControlTransaction, usize), ControlError> {
    name_retention_step(&transaction, "pruning expired runs");
    let cutoff = transaction.now - TimeDelta::days(i64::from(days));
    let keep_activity = if transaction.store.host().prefix
        == dagnet_store::migrations::constants::DAGNET_SCHEMA.prefix
    {
        "AND r.run_id NOT IN (SELECT latest.run_id FROM (SELECT k.run_id, \
         ROW_NUMBER() OVER (PARTITION BY k.snapshot_id ORDER BY k.ended_at DESC, k.run_id DESC) AS position \
         FROM {prefix}publications p JOIN {prefix}runs k ON k.snapshot_id=p.snapshot_id \
         WHERE p.name<>'default' AND p.retired_at IS NULL AND k.ended_at IS NOT NULL) latest WHERE latest.position=1)"
    } else {
        ""
    };
    let (mut transaction, rows) = query(
        transaction,
        &EXPIRED_RUNS.replace("{keep_activity}", keep_activity),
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

/// Select the standalone SQLite index explicitly: without statistics SQLite searches by run or type and sorts the entire history.
pub(crate) fn event_page(store: &ControlStore, (index, predicate): (&str, &str)) -> String {
    let hint = match store {
        ControlStore::Sqlite(sqlite)
            if sqlite.host.prefix == dagnet_store::migrations::constants::DAGNET_SCHEMA.prefix =>
        {
            format!(" INDEXED BY {{prefix}}{index}")
        }
        _ => String::new(),
    };
    format!(
        "DELETE FROM {{event_log}} WHERE storage_id IN (SELECT storage_id FROM {{event_log}}{hint} \
        WHERE {predicate} AND run_id IS NULL AND occurred_at<$1 ORDER BY occurred_at, storage_id LIMIT $2) RETURNING storage_id"
    )
}

/// Attribute the writer hold to the retention pass that owns this page.
fn name_retention_step(transaction: &ControlTransaction, name: &'static str) {
    if let Some(writer) = transaction.writer() {
        writer.step.get_or_init(|| LeaseStep { name, run_id: None });
    }
}

/// Drain one retention policy in short transactions, each labeled for writer diagnostics.
pub(crate) async fn drain_step(
    store: &ControlStore,
    (name, sql): (&'static str, &str),
    cutoffs: impl Fn(DateTime<Utc>) -> Vec<Parameter>,
) -> Result<(), ControlError> {
    loop {
        let deleted = write(store, |transaction| async {
            name_retention_step(&transaction, name);
            let mut parameters = cutoffs(transaction.now);
            parameters.push(Parameter::Integer(HEARTBEAT_PAGE as i64));
            let (transaction, rows) = query(transaction, sql, parameters).await?;
            Ok((transaction, rows.len()))
        })
        .await?;
        if deleted < HEARTBEAT_PAGE {
            return Ok(());
        }
        tokio::task::yield_now().await;
    }
}
