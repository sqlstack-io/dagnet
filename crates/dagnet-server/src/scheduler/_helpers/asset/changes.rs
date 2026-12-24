//! A person's cancel or rerun of an asset run: authorized on the nodes the run builds and writes, and a rerun frozen from its source run's request.

use std::collections::BTreeSet;

use dagnet_auth::access::main::decisions::authorize_person::authorize_person;
use dagnet_auth::access::models::PermissionScope;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use uuid::Uuid;

use crate::access::main::authorize_listing::authorize_listing;
use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::groups::models::RunStatus;
use crate::runs::constants::UNFINISHED_NODE_STATUSES;
use crate::runs::models::{RerunRequest, RunAction};
use crate::runs::types::RunHost;
use crate::scheduler::models::{AssetRun, AssetRunHost};

/// The permission a person's `action` on a run needs.
pub(crate) const fn run_action(action: RunAction) -> Action {
    match action {
        RunAction::Rerun => Action::RunRerun,
        RunAction::Cancel => Action::RunCancel,
    }
}

/// The person may take `action` on every node `run` builds or writes; execution is never a default role's.
pub(crate) async fn authorize_asset_run(
    transaction: ControlTransaction,
    credentials: (&AuditContext, Uuid),
    (run, action): (&AssetRun, Action),
) -> Result<(ControlTransaction, AuditContext), ControlError> {
    authorize_person(
        transaction,
        credentials,
        &PermissionScope {
            nodes: run.selection.union(&run.write_set).cloned().collect(),
            ..PermissionScope::action(action, Some((run.location_id, run.target.as_str())))
        },
        DefaultRole::None,
    )
    .await
}

/// Authorize a cancel of run `run_id`; one that doesn't exist is refused once the person may cancel some run.
pub(crate) async fn authorize_asset_cancel(
    transaction: ControlTransaction,
    credentials: (&AuditContext, Uuid),
    run_id: Uuid,
) -> Result<(ControlTransaction, AuditContext), ControlError> {
    let (transaction, source) = stored_run(transaction, run_id).await?;
    let Some((run, _)) = source else {
        authorize_person(
            transaction,
            credentials,
            &PermissionScope::action(Action::RunCancel, None),
            DefaultRole::None,
        )
        .await?;
        return Err(ControlError::Invalid("run does not exist".into()));
    };
    authorize_asset_run(transaction, credentials, (&run, Action::RunCancel)).await
}

/// The source run's request as its rerun: whole, of named nodes, or from failure; authorized when `credentials` name a person.
pub(crate) async fn freeze_rerun(
    transaction: ControlTransaction,
    (context, credentials): (&AuditContext, Option<Uuid>),
    request: &RerunRequest,
) -> Result<(ControlTransaction, (AuditContext, AssetRun)), ControlError> {
    let (mut transaction, source) = stored_run(transaction, request.source_run_id).await?;
    let Some((mut frozen, status)) = source else {
        if let Some(credentials) = credentials {
            authorize_person(
                transaction,
                (context, credentials),
                &PermissionScope::action(Action::RunRerun, None),
                DefaultRole::None,
            )
            .await?;
        }
        return Err(ControlError::Invalid("source run was not found".into()));
    };
    let named: BTreeSet<&str> = request.nodes.iter().map(String::as_str).collect();
    if !named.is_empty() {
        if request.from_failure {
            return Err(ControlError::Invalid(
                "rerun either named nodes or from failure".into(),
            ));
        }
        if let Some(credentials) = credentials {
            (transaction, _) = authorize_listing::<Action>(
                transaction,
                (context, credentials),
                (frozen.location_id, &frozen.target),
                DefaultRole::None,
            )
            .await?;
        }
        frozen.selection.retain(|key| named.contains(key.as_str()));
    }
    if request.from_failure {
        let rows;
        (transaction, rows) = query(
            transaction,
            &format!(
                "SELECT node_key FROM {{prefix}}run_nodes WHERE run_id=$1 AND kind IN ({}) AND status IN ({UNFINISHED_NODE_STATUSES})",
                AssetRunHost::LISTED_NODE_KINDS
            ),
            vec![Parameter::Id(request.source_run_id)],
        )
        .await?;
        let failed: BTreeSet<&str> = rows
            .iter()
            .filter_map(|row| row["node_key"].as_str())
            .collect();
        frozen.selection.retain(|key| failed.contains(key.as_str()));
    }
    let narrowed = frozen.selection.len();
    frozen.write_set = rerun_writes(&frozen, &frozen.selection);
    frozen.chain_run_id = Some(frozen.chain_run_id.unwrap_or(request.source_run_id));
    frozen.rerun_of_run_id = Some(request.source_run_id);
    frozen.run_id = request.run_id;
    frozen.parent_run_id = None;
    frozen.member_attempt = None;
    frozen.trigger_id = None;
    frozen.tick_id = None;
    frozen.requested_by = Some(context.actor.clone());
    frozen.priority = request.priority;
    let mut context = context.clone();
    if let Some(credentials) = credentials {
        (transaction, context) = authorize_asset_run(
            transaction,
            (&context, credentials),
            (&frozen, Action::RunRerun),
        )
        .await?;
        frozen.requested_by = Some(context.actor.clone());
    }
    if !status.is_terminal() {
        return Err(ControlError::Invalid(
            "rerun requires a terminal source run".into(),
        ));
    }
    if request.from_failure && frozen.selection.is_empty() {
        return Err(ControlError::Invalid(
            "source run has no failed, cancelled, skipped or unreached nodes".into(),
        ));
    }
    if !named.is_empty() && narrowed != named.len() {
        return Err(ControlError::Invalid(
            "rerun nodes must be in the source run's selection".into(),
        ));
    }
    Ok((transaction, (context, frozen)))
}

/// The assets of `selection` that `source` writes: a rerun writes no asset its source run didn't.
pub(crate) fn rerun_writes(source: &AssetRun, selection: &BTreeSet<String>) -> BTreeSet<String> {
    source.write_set.intersection(selection).cloned().collect()
}

/// Run `run_id`'s stored request and status; none when there is no such run.
async fn stored_run(
    transaction: ControlTransaction,
    run_id: Uuid,
) -> Result<(ControlTransaction, Option<(AssetRun, RunStatus)>), ControlError> {
    let (transaction, rows) = query(
        transaction,
        "SELECT request_json, status FROM {prefix}runs WHERE run_id=$1",
        vec![Parameter::Id(run_id)],
    )
    .await?;
    let invalid = |error: serde_json::Error| ControlError::Invalid(error.to_string());
    let run = rows
        .into_iter()
        .next()
        .map(|row| {
            Ok::<_, ControlError>((
                serde_json::from_value(row["request_json"].clone()).map_err(invalid)?,
                serde_json::from_value(row["status"].clone()).map_err(invalid)?,
            ))
        })
        .transpose()?;
    Ok((transaction, run))
}
