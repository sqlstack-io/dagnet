//! Plan the same retry and resumed attempts as a submission without queuing them.
use crate::groups::models::RetrySource;
use crate::runs::_helpers::requests::member_retry::{group_version, plan_retry, retry_source};
use crate::runs::main::groups::load_group::load_group;
use crate::runs::models::{JobGroupContext, RetryMemberRequest, RunAction};
use crate::runs::types::{RunHost, RunRequestFields};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::models::{ControlStore, TransactionMode};
use uuid::Uuid;
pub(crate) async fn preview_member_retry<H: RunHost>(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    request: &RetryMemberRequest,
) -> Result<(JobGroupContext<H>, H::Request, Vec<H::Request>), ControlError> {
    let read = begin(store, TransactionMode::Read).await?;
    let (read, rows) = group_version(read, (request.job_group_run_id, &request.job_key)).await?;
    if rows.is_empty() {
        H::authorize_action(read, credentials, RunAction::Rerun).await?;
        return Err(ControlError::Invalid("group run was not found".into()));
    }
    let (read, group) = load_group::<H>(read, request.job_group_run_id).await?;
    let member = group
        .children
        .iter()
        .find(|child| child.request_json.job_key() == Some(request.job_key.as_str()));
    let run = member.map_or(&group.parent.request_json, |member| &member.request_json);
    let (read, _) = H::authorize_run(read, credentials, (run, RunAction::Rerun)).await?;
    let (_, source) = retry_source(&group, &request.job_key)?;
    let read = if source == RetrySource::Stop {
        H::authorize_run(read, credentials, (run, RunAction::Cancel))
            .await?
            .0
    } else {
        read
    };
    let (retry, resumed) = plan_retry(read, &group, request).await?;
    Ok((group, retry, resumed))
}
