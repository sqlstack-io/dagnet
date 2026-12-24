use crate::runs::_helpers::groups::versions::{
    fit_versions, generation_of, newest_group, own_on_newest, record_versions, stale_reads,
};
use crate::runs::_helpers::lifecycle::queued::{record_stale_reads, reproject_queued_run};
use crate::runs::types::{RunHost, RunRequestFields};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;
/// The request `request` starts with: a member of a group whose version policy is `newest` moves to the newest published version, from the location's current snapshot down to its own, that can still serve it, and keeps the inputs it reads that are stale. On its group run it records each newer version it passed over and, when it starts on a newer version than the group, that it does. Every other run starts as queued.
pub async fn member_on_newest<H: RunHost>(
    transaction: ControlTransaction,
    request: &H::Request,
) -> Result<(ControlTransaction, H::Request), ControlError> {
    let Some(parent_id) = request.parent_run_id() else {
        return own_on_newest::<H>(transaction, request).await;
    };
    let (mut transaction, newest) = newest_group::<H>(transaction, (parent_id, request)).await?;
    let Some((parent, versions)) = newest else {
        return Ok((transaction, request.clone()));
    };
    let (skipped, moved);
    (transaction, skipped, moved) =
        fit_versions::<H>(transaction, (&parent, request), &versions).await?;
    let mut starting: H::Request = moved
        .as_ref()
        .map_or_else(|| request.clone(), |(fitting, _)| fitting.clone());
    let reads;
    (transaction, reads) = stale_reads::<H>(transaction, (parent_id, &starting)).await?;
    starting.set_stale_reads(reads);
    if moved.is_some() {
        let unclaimed;
        (transaction, unclaimed) = reproject_queued_run::<H>(transaction, &starting, None).await?;
        if !unclaimed {
            return Ok((transaction, request.clone()));
        }
    } else if !starting.stale_reads().is_empty() {
        transaction = record_stale_reads::<H>(transaction, &starting).await?;
    }
    let Some(first) = versions.first() else {
        return Ok((transaction, starting));
    };
    let own: i64 = generation_of(first, "own_generation")?;
    let generations = (
        moved.map_or(own, |(_, generation)| generation),
        generation_of(first, "group_generation")?,
    );
    let transaction =
        record_versions::<H>(transaction, (parent_id, &starting), (&skipped, generations)).await?;
    Ok((transaction, starting))
}
