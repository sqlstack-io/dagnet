//! What of a target's discovered sets a person sees: the nodes they may view, and the sets and assets those nodes come from.

use std::collections::BTreeSet;

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::discovered_sets::models::{DiscoveredNodeReadback, DiscoveredSetReadback};
use dagnet_auth::access::main::decisions::decide_grant::decide_grant;
use dagnet_auth::access::main::decisions::person_role_rows::person_role_rows;
use dagnet_auth::access::models::{GrantDecision, PermissionScope};
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// The snapshot's nodes the person may view; `None` when they may view every one of them.
pub(crate) async fn viewable_nodes<A: AccessAction>(
    transaction: ControlTransaction,
    (principal_id, default_role): (Uuid, DefaultRole),
    (location_id, target, snapshot_id): (Uuid, &str, Uuid),
) -> Result<(ControlTransaction, Option<BTreeSet<String>>), ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let (transaction, rows) = query(
        transaction,
        "SELECT node_key FROM {prefix}snapshot_nodes WHERE snapshot_id=$1",
        vec![Parameter::Id(snapshot_id)],
    )
    .await?;
    let nodes: BTreeSet<String> = rows
        .iter()
        .filter_map(|row| row["node_key"].as_str().map(str::to_owned))
        .collect();
    let (transaction, roles) =
        person_role_rows(transaction, principal_id, Some(target.into())).await?;
    let scope = PermissionScope {
        action: A::VIEW,
        location_id: Some(location_id),
        target: Some(target.into()),
        nodes,
    };
    let viewable = match decide_grant(&roles.unwrap_or_default(), &scope, default_role) {
        GrantDecision::Granted(_) => None,
        GrantDecision::Denied(missing) => {
            let mut viewable = scope.nodes;
            for node in &missing {
                viewable.remove(node);
            }
            Some(viewable)
        }
    };
    Ok((transaction, viewable))
}

/// Each set with only its nodes in `viewable` and the assets they belong to; a set none of whose nodes is viewable is left out. Every set when `viewable` is `None`.
pub(crate) fn viewable_sets(
    sets: Vec<DiscoveredSetReadback>,
    viewable: Option<&BTreeSet<String>>,
) -> Vec<DiscoveredSetReadback> {
    let Some(viewable) = viewable else {
        return sets;
    };
    sets.into_iter()
        .filter_map(|mut set| {
            set.nodes.retain(|node| viewable.contains(&node.key));
            let nodes = &set.nodes;
            set.assets.retain(|asset| feeds(nodes, asset));
            (!set.nodes.is_empty()).then_some(set)
        })
        .collect()
}

/// Whether any of `nodes` belongs to `asset`.
fn feeds(nodes: &[DiscoveredNodeReadback], asset: &str) -> bool {
    nodes.iter().any(|node| node.asset == asset)
}
