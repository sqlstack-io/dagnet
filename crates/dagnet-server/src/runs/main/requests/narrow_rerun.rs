//! Narrow before computing host write sets. Report invalid selections only after execution authorization.
use crate::access::main::authorize_listing::authorize_listing;
use crate::api::models::DefaultRole;
use crate::runs::constants::UNFINISHED_NODE_STATUSES;
use crate::runs::models::{RerunRequest, RerunSelection};
use crate::runs::types::RunHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use std::collections::BTreeSet;
use uuid::Uuid;

pub async fn narrow_rerun<H: RunHost, A: AccessAction + Send + Sync>(
    mut transaction: ControlTransaction,
    (context, credentials): (&AuditContext, Option<Uuid>),
    (request, scope, selection): (&RerunRequest, (Uuid, &str), &mut BTreeSet<String>),
) -> Result<(ControlTransaction, RerunSelection), ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let named: BTreeSet<&str> = request.nodes.iter().map(String::as_str).collect();
    if !named.is_empty() {
        if request.from_failure {
            return Err(ControlError::Invalid(
                "rerun either named nodes or from failure".into(),
            ));
        }
        if let Some(credentials) = credentials {
            (transaction, _) = authorize_listing::<A>(
                transaction,
                (context, credentials),
                scope,
                DefaultRole::None,
            )
            .await?;
        }
        selection.retain(|key| named.contains(key.as_str()));
    }
    if request.from_failure {
        let rows;
        (transaction, rows) = query(
            transaction,
            &format!(
                "SELECT node_key FROM {{prefix}}run_nodes WHERE run_id=$1 AND kind IN ({}) AND status IN ({UNFINISHED_NODE_STATUSES})",
                H::LISTED_NODE_KINDS
            ),
            vec![Parameter::Id(request.source_run_id)],
        )
        .await?;
        let failed: BTreeSet<&str> = rows
            .iter()
            .filter_map(|row| row["node_key"].as_str())
            .collect();
        selection.retain(|key| failed.contains(key.as_str()));
    }
    Ok((
        transaction,
        RerunSelection {
            from_failure: request.from_failure,
            missing_named: !named.is_empty() && selection.len() != named.len(),
        },
    ))
}
