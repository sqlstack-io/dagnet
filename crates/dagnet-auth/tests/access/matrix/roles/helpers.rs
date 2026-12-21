use crate::authorization::{
    actions::Action, location_helpers::create_location, matrix_types::RoleFixture,
};
use dagnet_auth::{
    access::{
        main::{
            administrators::assign_builtin_role::assign_builtin_role,
            people::bootstrap_user::bootstrap_user,
        },
        models::{RoleAssignmentRequest, RoleKey},
    },
    credentials::{main::identities::create_principal::create_principal, models::AuditContext},
};
use dagnet_store::store::{
    errors::ControlError,
    main::{begin::begin, commit::commit, query::query},
    models::{ControlStore, Parameter, TransactionMode},
};
use uuid::Uuid;
pub(crate) const SUPPORT_ROLE: &str = "orders_support";
pub(crate) async fn assign(
    store: &ControlStore,
    (context, principal): (&AuditContext, &Uuid),
    request: RoleAssignmentRequest,
) {
    assert!(
        assign_builtin_role::<Action>(store, (context, *principal), &request)
            .await
            .expect("assign")
    );
}
pub(crate) async fn role_fixture(store: &ControlStore) -> RoleFixture {
    let context = AuditContext {
        actor: "orders-admin".into(),
        granting_role: "admin".into(),
        request_id: Uuid::now_v7(),
        ip_address: None,
    };
    let administrator = bootstrap_user(store, &context, "orders-admin")
        .await
        .expect("admin");
    let member_id = create_principal(store, &context, "support-person")
        .await
        .expect("member");
    let location_id = create_location(store, "orders", "orders-admin")
        .await
        .expect("location");
    let snapshot = Uuid::now_v7();
    let mut tx = begin(store, TransactionMode::Write).await.expect("begin");
    for (sql,args) in [
("INSERT INTO dgn_snapshots (snapshot_id,location_id,target,generation,git_dirty,environment_hash,dgn_version,manifest_digest,published_at) VALUES ($1,$2,'development',1,false,'env','1','manifest','2020-01-01T00:00:00Z')",vec![Parameter::Id(snapshot),Parameter::Id(location_id)]),
("INSERT INTO dgn_current_snapshots VALUES ($1,'development',$2)",vec![Parameter::Id(location_id),Parameter::Id(snapshot)]),
("INSERT INTO dgn_node_definitions VALUES ('model',$1)",vec![Parameter::Bytes(vec![1])]),
("INSERT INTO dgn_effective_roles VALUES ($1,'development','orders_support',$2)",vec![Parameter::Id(location_id),Parameter::Text(r#"[{"nodes":["tag:orders"],"permissions":["view"],"resolved_nodes":{"tag:orders":["orders"]}}]"#.into())])]{(tx,_)=query(tx,sql,args).await.expect("fixture");}
    for node in ["customers", "inventory", "orders", "products"] {
        (tx,_)=query(tx,"INSERT INTO dgn_snapshot_nodes (snapshot_id,node_key,node_kind,node_hash) VALUES ($1,$2,'model','model')",vec![Parameter::Id(snapshot),Parameter::Text(node.into())]).await.expect("node");
    }
    commit(tx).await.expect("commit");
    assign(
        store,
        (&context, &administrator),
        RoleAssignmentRequest {
            principal_id: member_id,
            role: RoleKey::Custom(SUPPORT_ROLE.into()),
            location_id: Some(location_id),
            target: None,
            revoke: false,
        },
    )
    .await;
    RoleFixture {
        context,
        administrator,
        location_id,
        member_id,
    }
}
pub(crate) fn denial(error: ControlError) -> String {
    let reason = error.to_string();
    let reason = reason.trim_start_matches("control-plane operation denied: ");
    reason
        .split("; decision ")
        .next()
        .unwrap_or_default()
        .to_owned()
}
