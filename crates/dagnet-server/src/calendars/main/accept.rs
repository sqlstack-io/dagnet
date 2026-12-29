use crate::calendars::models::Checkpoint;
use dagnet_control::scheduler::models::Schedule;
use dagnet_store::store::{
    errors::ControlError,
    main::query::query,
    models::{ControlTransaction, Parameter as P},
};
use serde_json::json;
use uuid::Uuid;
pub(crate) async fn accept(
    tx: ControlTransaction,
    (id, snapshot, activation): (Uuid, Uuid, Uuid),
    (request, checkpoint): (Uuid, &Checkpoint),
) -> Result<ControlTransaction, ControlError> {
    let Schedule::Calendar { refresh_at, .. } = &checkpoint.definition.schedule else {
        return Err(ControlError::Invalid("Expected a calendar".into()));
    };
    let now = tx.now;
    let (tx, _) = query(
        tx,
        "INSERT INTO {prefix}calendar_results(request_id, trigger_id, snapshot_id, activation, completed_at, outcome, acceptance, refresh_at, checkpoint_json) \
             SELECT $1, $2, $3, $4, $5, $6, COALESCE(MAX(acceptance), 0)+1, $7, $8 \
             FROM {prefix}calendar_results \
             WHERE trigger_id=$2",
        vec![
            P::Id(request),
            P::Id(id),
            P::Id(snapshot),
            P::Id(activation),
            P::Time(now),
            P::Text(if request == activation { "activated" } else { "renewed" }.into()),
            P::Time(*refresh_at),
            P::Json(json!(checkpoint)),
        ],
    )
    .await?;
    Ok(tx)
}
