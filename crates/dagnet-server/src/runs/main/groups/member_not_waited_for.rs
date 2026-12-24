//! What a group member reads without waiting for, which its claim records, for a host that claims its runs itself.

use crate::group_outcomes::models::NotWaitedFor;
use crate::runs::_helpers::groups::selection::not_waited_for;
use crate::runs::types::RunHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

/// The members `request` reads from without waiting for them.
pub async fn member_not_waited_for<H: RunHost>(
    transaction: ControlTransaction,
    request: &H::Request,
) -> Result<(ControlTransaction, Vec<NotWaitedFor>), ControlError> {
    not_waited_for::<H>(transaction, request).await
}
