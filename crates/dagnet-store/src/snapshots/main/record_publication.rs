//! Bind a host's generation or compile error to one pending request in the same transaction.
use crate::snapshots::models::{Source, Target};
use crate::store::errors::ControlError;
use crate::store::main::query::query;
use crate::store::models::{ControlTransaction, NullKind, Parameter};
use uuid::Uuid;

/// A host writing its own snapshot header takes the checkout provenance from the stored request.
pub async fn record_publication(
    tx: ControlTransaction,
    (target, name, id): (&Target, &str, Uuid),
    outcome: Result<i64, &str>,
) -> Result<(ControlTransaction, Source), ControlError> {
    let mut args = target.key(name)?;
    args.extend([
        Parameter::Id(id),
        Parameter::Time(tx.now),
        outcome.map_or(Parameter::Null(NullKind::Integer), Parameter::Integer),
        Parameter::OptionalText(outcome.err().map(str::to_owned)),
    ]);
    let (tx, mut rows) = query(tx,
        "UPDATE {prefix}publications SET completed_at=$5,generation=$6,error=$7 \
         WHERE location_id=$1 AND target=$2 AND name=$3 AND snapshot_id=$4 AND completed_at IS NULL \
         RETURNING source", args).await?;
    let row = rows.pop().ok_or(ControlError::Fenced(None))?;
    let source = crate::snapshots::_helpers::publication::checkout_source(row)?;
    Ok((tx, source))
}
