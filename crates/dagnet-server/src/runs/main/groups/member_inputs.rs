//! Bind upstream verdicts and producer attempts at the same claim cutoff.

use crate::runs::_helpers::groups::selection::group_upstream_outcomes;
use crate::runs::main::groups::load_group::load_group;
use crate::runs::types::{MemberInputs, RunHost, RunRequestFields};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

pub(crate) async fn member_inputs<H: RunHost>(
    transaction: ControlTransaction,
    request: &H::Request,
) -> Result<(ControlTransaction, MemberInputs), ControlError> {
    let (Some(parent_id), Some(_)) = (request.parent_run_id(), request.job_key()) else {
        return Ok((transaction, Default::default()));
    };
    let (transaction, group) = load_group::<H>(transaction, parent_id).await?;
    let (transaction, mut outcomes) =
        group_upstream_outcomes(transaction, &group, &[request]).await?;
    Ok((
        transaction,
        outcomes.remove(&request.run_id()).unwrap_or_default(),
    ))
}
