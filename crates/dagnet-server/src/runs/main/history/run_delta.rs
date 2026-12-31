//! The default page's order and counts, but only the changed record and its group need describing.

use crate::runs::_helpers::lifecycle::reads::describe_runs;
use crate::runs::_helpers::state::history::runs_where;
use crate::runs::_helpers::state::page::select_page;
use crate::runs::types::RunHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use uuid::Uuid;

/// The host must apply its listing permissions to the records before sending them to a person.
pub async fn run_delta<H: RunHost>(
    transaction: ControlTransaction,
    scope: (Uuid, &str),
    id: Uuid,
) -> Result<(ControlTransaction, Vec<H::Record>, serde_json::Value), ControlError> {
    let (transaction, page) = select_page::<H>(transaction, scope, &Default::default()).await?;
    let (transaction, (runs, unreadable)) = runs_where::<H::Record>(
        H::RUN_FIELDS, transaction,
        "AND r.run_id IN ($4, (SELECT parent_run_id FROM {prefix}runs WHERE run_id=$4 AND location_id=$1 AND target=$2))",
        vec![Parameter::Id(scope.0), Parameter::Text(scope.1.into()), Parameter::Integer(2), Parameter::Id(id)],
    ).await?;
    let (transaction, runs) = describe_runs::<H>(transaction, scope, runs, false).await?;
    let delta = serde_json::json!({"order":page.runs, "counts":page.counts, "children":page.children,
        "next_cursor":page.next_cursor, "unreadable":unreadable});
    Ok((transaction, runs, delta))
}
