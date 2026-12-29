//! Submit the retry and its approved rebuilds atomically.
use crate::runs::main::groups::load_group::load_group;
use crate::runs::main::requests::member_retry_in::member_retry_in;
use crate::scheduler::_helpers::asset::retry::candidate;
use crate::scheduler::models::AssetRunHost;
use crate::scheduler::models::ConfirmRetry;
use dagnet_auth::credentials::main::audit::append_audit::append_audit;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::ControlStore;
use serde_json::json;
use uuid::Uuid;
/// Recompute after the normal retry's replay and permission checks, before releasing the writer.
pub(crate) async fn confirm_asset_retry(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    confirmation: &ConfirmRetry,
) -> Result<bool, ControlError> {
    let request = &confirmation.request;
    let (mut tx, applied) = member_retry_in::<AssetRunHost>(store, credentials, request).await?;
    if applied {
        let group;
        (tx, group) = load_group::<AssetRunHost>(tx, request.job_group_run_id).await?;
        let retry = group
            .children
            .iter()
            .map(|child| &child.request_json)
            .find(|run| run.run_id == request.run_id)
            .ok_or(ControlError::GroupChanged)?;
        let choice;
        (tx, choice) = candidate(tx, (&group, retry, &[]), (credentials.1, request.scope)).await?;
        if let Some((plan, runs)) = choice.filter(|(plan, _)| *plan == confirmation.plan) {
            let attempts: std::collections::BTreeMap<_, _> =
                runs.iter().map(|run| (&run.job_key, run.run_id)).collect();
            let (writer, authorized) =
                crate::scheduler::_helpers::asset::changes::authorize_asset_run(
                    tx,
                    credentials,
                    (retry, crate::access::models::Action::RunRerun),
                )
                .await?;
            tx = append_audit(writer, &authorized,
                (Uuid::new_v5(&request.run_id, b"retry-checkout"), "run.member_retry_moved"),
                (json!({"location_id": retry.location_id, "target": retry.target, "run_id": retry.run_id, "job_key": retry.job_key}),
                 json!({"snapshot_id": retry.snapshot_id, "group_run_id": request.job_group_run_id}),
                 json!({"plan": plan, "attempts": attempts})),
            ).await?;
            for run in runs {
                if group
                    .children
                    .iter()
                    .any(|child| child.request_json.run_id == run.run_id)
                {
                    let unclaimed;
                    (tx, unclaimed) = run.refreeze(tx).await?;
                    if !unclaimed {
                        return Err(ControlError::GroupChanged);
                    }
                } else {
                    tx = run.enqueue(tx).await?;
                }
            }
        }
    }
    commit(tx).await?;
    Ok(applied)
}
