//! A person's cancel or rerun of an asset run: authorized on the nodes the run builds and writes, and a rerun frozen from its source run's request.

use std::collections::BTreeSet;

use crate::scheduler::_helpers::asset::manual::{asset_nodes, grant_nodes, job_nodes};
use dagnet_auth::access::main::decisions::authorize_with_resolver::authorize_with_resolver;
use dagnet_auth::access::models::PermissionScope;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;
use uuid::Uuid;

use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::groups::models::RunStatus;
use crate::runs::main::requests::narrow_rerun::narrow_rerun;
use crate::runs::main::requests::rerun_source::rerun_source;
use crate::runs::models::RerunRequest;
use crate::scheduler::models::{AssetRun, AssetRunHost};

/// The person may take `action` on every node `run` builds or writes; execution is never a default role's.
pub(crate) async fn authorize_asset_run(
    transaction: ControlTransaction,
    credentials: (&AuditContext, Uuid),
    (run, action): (&AssetRun, Action),
) -> Result<(ControlTransaction, AuditContext), ControlError> {
    let (transaction, graph) = if run.snapshot.is_some() {
        let (transaction, nodes) = asset_nodes(transaction, run.snapshot_id).await?;
        let (transaction, jobs) = job_nodes(transaction, run.snapshot_id).await?;
        (transaction, Some((nodes, jobs)))
    } else {
        (transaction, None)
    };
    let resolve = |selector: &str| {
        graph.as_ref().map_or_else(Vec::new, |(nodes, jobs)| {
            grant_nodes((nodes, jobs), selector)
        })
    };
    authorize_with_resolver(
        transaction,
        credentials,
        (
            &PermissionScope {
                nodes: run.selection.union(&run.write_set).cloned().collect(),
                ..PermissionScope::action(action, Some((run.location_id, run.target.as_str())))
            },
            if graph.is_some() {
                Some(&resolve)
            } else {
                None
            },
        ),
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
    let (mut transaction, source) = rerun_source(
        transaction,
        (context, credentials),
        request.source_run_id,
        Action::RunRerun,
    )
    .await?;
    let invalid = |error: serde_json::Error| ControlError::Invalid(error.to_string());
    let mut frozen: AssetRun =
        serde_json::from_value(source["request_json"].clone()).map_err(invalid)?;
    if frozen.snapshot.is_some() {
        let (tx, retired) = dagnet_store::store::main::query::query(
            transaction,
            "SELECT snapshot_id FROM {prefix}publications WHERE snapshot_id=$1 AND retired_at IS NOT NULL",
            vec![dagnet_store::store::models::Parameter::Id(frozen.snapshot_id)],
        ).await?;
        if !retired.is_empty() {
            return Err(ControlError::Invalid(
                "Cannot rerun a retired snapshot".into(),
            ));
        }
        transaction = tx;
    }
    let status: RunStatus = serde_json::from_value(source["status"].clone()).map_err(invalid)?;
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
    frozen.retry = None;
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
