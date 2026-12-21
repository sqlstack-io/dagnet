use crate::actions::Action;
use axum::{
    Extension,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use dagnet_api::api::main::access_routes::access_routes;
use dagnet_auth::access::{
    main::service_accounts::create_service_account::create_service_account,
    models::{BuiltinRole, IssuedServiceKey, NewServiceAccount, ServiceAccountAuthority},
};
use dagnet_auth::credentials::{
    main::{
        identities::recorded_name::recorded_name,
        service_keys::{
            authenticate_service_key::authenticate_service_key,
            record_refused_key::record_refused_key, record_service_key_use::record_service_key_use,
        },
    },
    models::{AuditContext, AuthenticatedPerson, ServiceKeyCheck},
};
use dagnet_store::store::{
    main::{begin::begin, commit::commit, query::query},
    models::{ControlStore, Parameter, TransactionMode},
    types::Row,
};
use serde_json::Value;
use tower::ServiceExt;
use uuid::Uuid;
pub(crate) const SERVICE_KEY_PREFIX: &str = "dgnk_";
pub(crate) fn owner() -> AuditContext {
    AuditContext {
        actor: "local-control-store-owner".into(),
        granting_role: "control-store-owner".into(),
        request_id: Uuid::now_v7(),
        ip_address: None,
    }
}

/// A service account `name` with `role`, made by the owner, and its key.
pub(crate) async fn service_account(
    store: &ControlStore,
    name: &str,
    role: BuiltinRole,
) -> IssuedServiceKey {
    let request = NewServiceAccount {
        name: name.into(),
        description: None,
        role,
    };
    create_service_account::<Action>(
        store,
        (&owner(), ServiceAccountAuthority::Owner),
        (&request, None),
        SERVICE_KEY_PREFIX,
    )
    .await
    .expect("service account")
}
pub(crate) async fn rows(store: &ControlStore, table: &str) -> Vec<Row> {
    let (transaction, rows) = query(
        begin(store, TransactionMode::Read).await.expect("read"),
        &format!("SELECT * FROM {table}"),
        Vec::new(),
    )
    .await
    .expect("rows");
    commit(transaction).await.expect("finish read");
    rows
}

/// Ends every rotation overlap of `principal_id` now, as if its time had passed.
pub(crate) async fn end_overlaps(store: &ControlStore, principal_id: Uuid) {
    let (transaction, _) = query(
        begin(store, TransactionMode::Write).await.expect("write"),
        "UPDATE dgn_service_account_keys SET expires_at=$1 WHERE principal_id=$2 AND expires_at IS NOT NULL",
        vec![
            Parameter::Time(chrono::Utc::now() - chrono::Duration::seconds(1)),
            Parameter::Id(principal_id),
        ],
    )
    .await
    .expect("end overlaps");
    commit(transaction).await.expect("commit");
}

pub(crate) async fn authenticate(store: &ControlStore, key: &str) -> Result<String, &'static str> {
    let now = chrono::Utc::now();
    let check = authenticate_service_key(store, key, now)
        .await
        .expect("authenticate");
    let ServiceKeyCheck::Accepted(identity) = check else {
        let ServiceKeyCheck::Refused {
            principal_id,
            key_id,
            reason,
        } = check
        else {
            panic!("expected a known key")
        };
        record_refused_key(store, &owner(), (principal_id, key_id, reason))
            .await
            .expect("audit");
        return Err(reason);
    };
    let name = recorded_name(store, identity.principal_id)
        .await
        .expect("lookup")
        .expect("name");
    record_service_key_use(store, identity, now)
        .await
        .expect("record");
    Ok(name)
}
pub(crate) async fn post(
    store: &ControlStore,
    principal: Uuid,
    path: &str,
    body: &Value,
) -> (StatusCode, Value) {
    request(store, principal, (Method::POST, path, body)).await
}
pub(crate) async fn get(store: &ControlStore, principal: Uuid, path: &str) -> (StatusCode, Value) {
    request(store, principal, (Method::GET, path, &Value::Null)).await
}
pub(crate) async fn request(
    store: &ControlStore,
    principal: Uuid,
    (method, path, body): (Method, &str, &Value),
) -> (StatusCode, Value) {
    let router = access_routes::<Action>(SERVICE_KEY_PREFIX)
        .with_state(store.clone())
        .layer(Extension(AuthenticatedPerson(principal, None)))
        .layer(Extension(AuditContext {
            actor: format!("principal:{principal}"),
            ..owner()
        }));
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .expect("request");
    let response = router.oneshot(request).await.expect("dispatch");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    (status, serde_json::from_slice(&bytes).expect("json"))
}
