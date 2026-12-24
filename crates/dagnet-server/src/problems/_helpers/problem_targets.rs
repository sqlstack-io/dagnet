//! The targets a problem query names, and rows tiered by the host's fact.

use std::collections::BTreeSet;

use uuid::Uuid;

use crate::acknowledgements::models::ProblemTier;
use crate::problems::models::ProblemTarget;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::types::Row;

/// The distinct targets of `rows` within the scope.
pub(crate) fn problem_targets(
    rows: Vec<Row>,
    within: impl Fn(Uuid, &str) -> bool,
) -> Result<BTreeSet<(Uuid, String)>, ControlError> {
    Ok(rows
        .into_iter()
        .map(|row| {
            let target: ProblemTarget = decode_row(row)?;
            Ok((target.location_id, target.target))
        })
        .collect::<Result<BTreeSet<_>, ControlError>>()?
        .into_iter()
        .filter(|(location_id, target)| within(*location_id, target))
        .collect())
}

/// `row` with `tier`, which the host decides for each kind of problem.
pub(crate) fn tiered(mut row: Row, tier: ProblemTier) -> Row {
    row.insert("tier".to_owned(), serde_json::json!(tier));
    row
}
