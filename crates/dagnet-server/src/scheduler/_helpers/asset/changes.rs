//! A person's cancel or rerun of an asset run: authorized on the nodes the run builds and writes, and a rerun frozen from its source run's request.

use std::collections::BTreeSet;

use dagnet_auth::access::main::decisions::authorize_person::authorize_person;
use dagnet_auth::access::models::PermissionScope;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use uuid::Uuid;

use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::groups::models::RunStatus;
use crate::runs::main::requests::narrow_rerun::narrow_rerun;
use crate::runs::models::RerunRequest;
use crate::scheduler::models::{AssetRun, AssetRunHost};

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
    let narrowed;
    (transaction, narrowed) = narrow_rerun::<AssetRunHost, Action>(
        transaction,
        (context, credentials),
        (
            request,
            (frozen.location_id, &frozen.target),
            &mut frozen.selection,
        ),
    )
    .await?;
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
    narrowed.validate(status.is_terminal(), frozen.selection.is_empty())?;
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
