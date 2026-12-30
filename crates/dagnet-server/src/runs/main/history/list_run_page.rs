//! Read the narrow filter columns for one window. Only the requested rows need the host's full record.

use crate::runs::_helpers::lifecycle::reads::describe_runs;
use crate::runs::_helpers::state::history::runs_where;
use crate::runs::_helpers::state::page::{normalize, select_page};
use crate::runs::models::{RunPage, RunRowQuery};
use crate::runs::types::RunHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use uuid::Uuid;

pub(crate) async fn list_run_page<H: RunHost>(
    transaction: ControlTransaction,
    (location_id, target): (Uuid, &str),
    mut query: RunRowQuery,
) -> Result<(ControlTransaction, RunPage<H::Record>), ControlError> {
    normalize(&mut query);
    let (
        transaction,
        RunPage {
            stamps,
            runs: ids,
            children,
            counts,
            next_cursor,
            unreadable,
        },
    ) = select_page::<H>(transaction, (location_id, target), &query).await?;
    let mut page = RunPage {
        stamps,
        runs: Vec::new(),
        unreadable,
        children,
        counts,
        next_cursor,
    };
    if !ids.is_empty() {
        let mut parameters = vec![Parameter::Id(location_id), Parameter::Text(target.into())];
        parameters.push(Parameter::Integer(ids.len() as i64));
        parameters.extend(ids.into_iter().map(Parameter::Id));
        let filter = format!(
            "AND r.run_id IN ({}) ORDER BY r.queued_at DESC, r.run_id DESC",
            Parameter::placeholders(4..=parameters.len())
        );
        let (transaction, (runs, unreadable)) =
            runs_where::<H::Record>(H::RUN_FIELDS, transaction, &filter, parameters).await?;
        let (transaction, runs) =
            describe_runs::<H>(transaction, (location_id, target), runs, false).await?;
        page.runs = runs;
        page.unreadable = unreadable;
        return Ok((transaction, page));
    }
    Ok((transaction, page))
}
