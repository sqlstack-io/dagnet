//! Preview the extra work before moving a retry to the serving checkout.
use crate::runs::main::requests::preview_member_retry::preview_member_retry;
use crate::runs::models::RetryMemberRequest;
use crate::scheduler::_helpers::asset::retry::candidate;
use crate::scheduler::models::AssetRunHost;
use crate::scheduler::models::RetryPlan;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::ControlStore;
use dagnet_store::store::models::TransactionMode;
use uuid::Uuid;
pub(crate) async fn preview_asset_retry(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    request: &RetryMemberRequest,
) -> Result<Option<RetryPlan>, ControlError> {
    let (group, retry, resumed) =
        preview_member_retry::<AssetRunHost>(store, credentials, request).await?;
    let read = begin(store, TransactionMode::Read).await?;
    let (read, plan) = candidate(
        read,
        (&group, &retry, &resumed),
        (credentials.1, request.scope),
    )
    .await?;
    commit(read).await?;
    Ok(plan.map(|(plan, _)| plan))
}
