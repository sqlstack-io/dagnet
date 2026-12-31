//! Select the subscribed window, describing only changed records and the replacement at its edge.

use crate::runs::_helpers::lifecycle::reads::describe_runs;
use crate::runs::_helpers::state::history::runs_where;
use crate::runs::_helpers::state::page::{normalize, select_page};
use crate::runs::models::{RunRowQuery, RunView};
use crate::runs::types::{RunHost, RunRecordFields};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use uuid::Uuid;

/// The host must apply its listing permissions to the records before sending them to a person.
pub async fn run_delta<H: RunHost>(
    transaction: ControlTransaction,
    scope: (Uuid, &str),
    id: Uuid,
    view: &RunView,
) -> Result<(ControlTransaction, Vec<H::Record>, serde_json::Value), ControlError> {
    let mut query = view.query.clone();
    if let Some(hours) = view.hours {
        query.since = Some(transaction.now - chrono::TimeDelta::hours(i64::from(hours)));
    }
    normalize(&mut query);
    let (transaction, page) = select_page::<H>(transaction, scope, &query).await?;
    let edge = page
        .runs
        .last()
        .copied()
        .filter(|_| {
            query
                .tab
                .as_deref()
                .is_some_and(|tab| tab != crate::runs::constants::ALL_RUNS_TAB)
                || !query.filter.statuses.is_empty()
        })
        .unwrap_or(id);
    let (mut transaction, (runs, unreadable)) = runs_where::<H::Record>(
        H::RUN_FIELDS, transaction,
        "AND r.run_id IN ($4, $5, (SELECT parent_run_id FROM {prefix}runs WHERE run_id=$4 AND location_id=$1 AND target=$2))",
        vec![Parameter::Id(scope.0), Parameter::Text(scope.1.into()), Parameter::Integer(3), Parameter::Id(id), Parameter::Id(edge)],
    ).await?;
    let mut members: std::collections::BTreeMap<Uuid, Vec<Uuid>> = Default::default();
    if let Some(parent) = runs
        .iter()
        .find(|row| row.run_id() == id)
        .and_then(|row| row.parent_run_id())
        && view.expanded.contains(&parent)
        && page.runs.contains(&parent)
    {
        let children;
        (transaction, children) = select_page::<H>(
            transaction,
            scope,
            &RunRowQuery {
                parent_run_id: Some(parent),
                include_children: true,
                limit: Some(200),
                ..Default::default()
            },
        )
        .await?;
        members.insert(parent, children.runs);
    }
    let (transaction, runs) = describe_runs::<H>(transaction, scope, runs, false).await?;
    let delta = serde_json::json!({"order":page.runs, "counts":page.counts, "children":page.children, "members":members,
        "next_cursor":page.next_cursor, "unreadable":unreadable});
    Ok((transaction, runs, delta))
}
