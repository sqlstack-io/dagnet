//! A target whose current snapshot discovered two sets over five item nodes, and readers with a role on it.

use crate::discovered_sets::test_types::SeenSet;
use crate::location_helpers::create_location;
use dagnet_auth::access::main::administrators::assign_builtin_role::assign_builtin_role;
use dagnet_auth::access::main::people::bootstrap_user::bootstrap_user;
use dagnet_auth::access::models::{RoleAssignmentRequest, RoleKey};
use dagnet_auth::credentials::main::identities::create_principal::create_principal;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_server::access::models::Action;
use dagnet_server::discovered_sets::models::{
    DiscoveredNodeReadback, DiscoveredReadback, DiscoveredSetReadback,
};
use dagnet_store::store::main::compress::compress;
use dagnet_store::store::main::query::query;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::{ControlStore, Parameter};
use serde_json::json;
use uuid::Uuid;

pub(crate) const TARGET: &str = "development";

/// Every item node the snapshot holds: `regions` feeds two assets with two items each, `warehouses` one asset with one item.
pub(crate) const ITEM_NODES: [&str; 5] = [
    "asset:load_customers[eu]",
    "asset:load_customers[us]",
    "asset:load_inventory[north]",
    "asset:load_orders[eu]",
    "asset:load_orders[us]",
];

/// The administrator's audit context and the location whose current snapshot discovered the sets.
pub(crate) async fn discovered_target(store: &ControlStore) -> (AuditContext, Uuid, Uuid) {
    let context = AuditContext {
        actor: "orders-admin".into(),
        granting_role: "admin".into(),
        request_id: Uuid::now_v7(),
        ip_address: None,
    };
    let administrator = bootstrap_user(store, &context, "orders-admin")
        .await
        .expect("administrator");
    let location_id = create_location(store, "orders", "orders-admin")
        .await
        .expect("location");
    let snapshot_id = Uuid::now_v7();
    let sets = json!({
        "regions": {"status": "ok", "result": {"tags": {}, "items": [
            {"id": "eu", "depends_on": [], "args": {"region": "eu"}},
            {"id": "us", "depends_on": [], "args": {"region": "us"}}]}},
        "warehouses": {"status": "ok", "result": {"tags": {}, "items": [
            {"id": "north", "depends_on": [], "args": {"warehouse": "north"}}]}},
    });
    let assets =
        json!({"regions": ["load_customers", "load_orders"], "warehouses": ["load_inventory"]});
    let documents: Vec<(&str, Vec<u8>)> = [("discovered", sets), ("discovered_assets", assets)]
        .into_iter()
        .map(|(kind, body)| {
            (
                kind,
                compress(body.to_string().as_bytes()).expect("compress"),
            )
        })
        .collect();
    write(store, move |transaction| {
        let documents = documents.clone();
        async move {
            let now = transaction.now;
            let (mut transaction, _) = query(
                transaction,
                "INSERT INTO {prefix}snapshots (snapshot_id, location_id, target, generation, git_dirty, \
                 environment_hash, {prefix}version, manifest_digest, published_at) \
                 VALUES ($1, $2, $3, 1, $4, 'e', '0', 'm', $5)",
                vec![
                    Parameter::Id(snapshot_id),
                    Parameter::Id(location_id),
                    Parameter::Text(TARGET.into()),
                    Parameter::Boolean(false),
                    Parameter::Time(now),
                ],
            )
            .await?;
            for (sql, parameters) in [
                (
                    "INSERT INTO {prefix}current_snapshots (location_id, target, snapshot_id) VALUES ($1, $2, $3)",
                    vec![Parameter::Id(location_id), Parameter::Text(TARGET.into()), Parameter::Id(snapshot_id)],
                ),
                (
                    "INSERT INTO {prefix}node_definitions (node_hash, body) VALUES ('asset', $1)",
                    vec![Parameter::Bytes(vec![1])],
                ),
            ] {
                (transaction, _) = query(transaction, sql, parameters).await?;
            }
            for node in ITEM_NODES {
                (transaction, _) = query(
                    transaction,
                    "INSERT INTO {prefix}snapshot_nodes (snapshot_id, node_key, node_kind, node_hash) VALUES ($1, $2, 'asset', 'asset')",
                    vec![Parameter::Id(snapshot_id), Parameter::Text(node.into())],
                )
                .await?;
            }
            for (kind, body) in documents {
                (transaction, _) = query(
                    transaction,
                    "INSERT INTO {prefix}documents (document_hash, body) VALUES ($1, $2)",
                    vec![Parameter::Text(kind.into()), Parameter::Bytes(body)],
                )
                .await?;
                (transaction, _) = query(
                    transaction,
                    "INSERT INTO {prefix}snapshot_documents (snapshot_id, kind, document_hash) VALUES ($1, $2, $2)",
                    vec![Parameter::Id(snapshot_id), Parameter::Text(kind.into())],
                )
                .await?;
            }
            Ok((transaction, ()))
        }
    })
    .await
    .expect("publish the discovered sets");
    (context, administrator, location_id)
}

/// A new person holding `role` on the location, after the location publishes `published_role` with view on its nodes.
pub(crate) async fn reader(
    store: &ControlStore,
    (context, administrator, location_id): (&AuditContext, Uuid, Uuid),
    (name, published_role, role): (&str, (&str, &[&str]), RoleKey),
) -> Uuid {
    let person = create_principal(store, context, name)
        .await
        .expect("person");
    let (role_key, nodes) = published_role;
    let grant = json!([{"nodes": ["tag:shown"], "permissions": ["view"], "resolved_nodes": {"tag:shown": nodes}}]);
    let parameters = vec![
        Parameter::Id(location_id),
        Parameter::Text(TARGET.into()),
        Parameter::Text(role_key.into()),
        Parameter::Text(grant.to_string()),
    ];
    write(store, move |transaction| {
        let parameters = parameters.clone();
        async move {
            query(
                transaction,
                "INSERT INTO {prefix}effective_roles (location_id, target, role_key, resolved_grants_json) VALUES ($1, $2, $3, $4)",
                parameters,
            )
            .await
        }
    })
    .await
    .expect("publish the custom role");
    let request = RoleAssignmentRequest {
        principal_id: person,
        role,
        location_id: Some(location_id),
        target: None,
        revoke: false,
    };
    assert!(
        assign_builtin_role::<Action>(store, (context, administrator), &request)
            .await
            .expect("assign the role"),
        "the role is newly assigned"
    );
    person
}

/// Each set read back as its name, assets and node keys.
pub(crate) fn seen_sets(readback: DiscoveredReadback) -> Vec<SeenSet> {
    readback.sets.into_iter().map(seen_set).collect()
}

fn seen_set(set: DiscoveredSetReadback) -> SeenSet {
    let keys: Vec<String> = set.nodes.into_iter().map(node_key).collect();
    (set.name, set.assets, keys)
}

fn node_key(node: DiscoveredNodeReadback) -> String {
    node.key
}

/// Expected sets in the form `seen_sets` returns.
pub(crate) fn owned_sets(sets: &[(&str, Vec<&str>, Vec<&str>)]) -> Vec<SeenSet> {
    sets.iter().map(owned_set).collect()
}

fn owned_set((name, assets, nodes): &(&str, Vec<&str>, Vec<&str>)) -> SeenSet {
    ((*name).to_owned(), texts(assets), texts(nodes))
}

fn texts(values: &[&str]) -> Vec<String> {
    values.iter().map(ToString::to_string).collect()
}
