//! Browser approval binds the CLI exchange to one immutable default checkout, never a session.
use crate::api::constants::PUBLICATION_RESULT_WINDOW;
use crate::api::main::{browser::_session_header::session_header, transport::_deny::deny};
use crate::api::models::{CliLoginClaimRequest, PublicationApproval, PublicationStart};
use crate::api::types::PublicationTargets;
use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::access::{
    main::decisions::authorize_person::authorize_person,
    models::{NoAmbientGrant, PermissionScope},
    types::AccessAction,
};
use dagnet_auth::credentials::{
    main::{
        audit::{
            append_audit::append_audit,
            reserve_authentication_attempt::reserve_authentication_attempt,
        },
        cli_login::new_exchange::new_exchange,
    },
    models::{AuditContext, AuthenticatedPerson, AuthenticationAttempt, ServiceKeyIdentity},
};
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use dagnet_store::store::{
    errors::ControlError,
    main::{
        begin::begin, commit::commit, query::query, query_records::query_records,
        read_records::read_records,
    },
    models::{ControlStore, Parameter, TransactionMode},
};
use serde_json::json;
use uuid::Uuid;

pub(crate) async fn start(
    State(store): State<ControlStore>,
    Extension(context): Extension<AuditContext>,
    targets: Option<Extension<PublicationTargets>>,
    Json(request): Json<PublicationStart>,
) -> Result<Response, ApiError> {
    let Some(Extension(targets)) = targets else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if !targets.contains_key(&request.target) {
        return Err(
            crate::api::_helpers::transport::publications::missing_store(&request.target).into(),
        );
    }
    if !reserve_authentication_attempt(&store, &context, AuthenticationAttempt::IdentityProvider)
        .await?
        .1
    {
        return Ok(StatusCode::TOO_MANY_REQUESTS.into_response());
    }
    let location_id = crate::api::_helpers::transport::publications::resolve_location(
        &store,
        &request.location_id,
    )
    .await?;
    let tx = begin(&store, TransactionMode::Write).await?;
    let now = tx.now;
    let (id, exchange) = new_exchange(&request.client_hash, now)?;
    let (tx, _) = query(
        tx,
        "DELETE FROM {prefix}publication_approvals WHERE flow_id IN (\
         SELECT a.flow_id FROM {prefix}publication_approvals a \
         LEFT JOIN {prefix}publications p ON p.snapshot_id=a.snapshot_id \
         WHERE (a.snapshot_id IS NULL AND a.expires_at<=$1) OR p.completed_at<=$2 LIMIT 1000)",
        vec![
            Parameter::Time(now),
            Parameter::Time(now - PUBLICATION_RESULT_WINDOW),
        ],
    )
    .await?;
    let (tx,_)=query(tx,"INSERT INTO {prefix}publication_approvals(flow_id,client_hash,browser_hash,location_id,target,checkout,expires_at) VALUES ($1,$2,$3,$4,$5,$6,$7)",vec![Parameter::Id(id),Parameter::Text(request.client_hash),Parameter::Text(sha256_hex(exchange.browser_code.as_bytes())),Parameter::Id(location_id),Parameter::Text(request.target),Parameter::Json(json!(request.checkout)),Parameter::Time(exchange.expires_at)]).await?;
    commit(tx).await?;
    Ok(Json(exchange).into_response())
}

pub(crate) async fn lookup(
    store: &ControlStore,
    secret: &str,
) -> Result<Option<PublicationApproval>, ControlError> {
    let now = chrono::Utc::now();
    let mut rows = read_records(
        store,
        "SELECT a.flow_id,a.location_id,a.target,a.checkout,a.approved_by,a.snapshot_id \
         FROM {prefix}publication_approvals a \
         LEFT JOIN {prefix}publications p ON p.snapshot_id=a.snapshot_id \
         WHERE a.client_hash=$1 AND ((a.snapshot_id IS NULL AND a.expires_at>$2) \
         OR (p.snapshot_id IS NOT NULL AND (p.completed_at IS NULL OR p.completed_at>$3)))",
        vec![
            Parameter::Text(sha256_hex(secret.as_bytes())),
            Parameter::Time(now),
            Parameter::Time(now - PUBLICATION_RESULT_WINDOW),
        ],
    )
    .await?;
    Ok(rows.pop())
}

pub(crate) async fn claim(
    State(store): State<ControlStore>,
    targets: Option<Extension<PublicationTargets>>,
    Json(request): Json<CliLoginClaimRequest>,
) -> Result<Response, ApiError> {
    if targets.is_none() {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let Some(row) = lookup(&store, &request.client_secret)
        .await?
        .filter(|row| row.flow_id == request.flow_id && row.snapshot_id.is_none())
    else {
        return Ok(StatusCode::GONE.into_response());
    };
    Ok(if row.approved_by.is_some() {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::ACCEPTED
    }
    .into_response())
}

pub(crate) async fn decide<A: AccessAction + Send + Sync>(
    (State(store), Extension(action)): (State<ControlStore>, Extension<A>),
    (Extension(context), Extension(person), service): (
        Extension<AuditContext>,
        Extension<AuthenticatedPerson>,
        Option<Extension<ServiceKeyIdentity>>,
    ),
    headers: HeaderMap,
    Json((code, decision)): Json<(String, Option<bool>)>,
) -> Result<Response, ApiError> {
    if service.is_some() || session_header(&headers) {
        return deny(&context);
    }
    let tx = begin(&store, TransactionMode::Write).await?;
    let now = tx.now;
    let (tx,mut rows)=query_records::<PublicationApproval>(tx,"SELECT flow_id,location_id,target,checkout,approved_by,snapshot_id FROM {prefix}publication_approvals WHERE browser_hash=$1 AND expires_at>$2 AND approved_by IS NULL AND NOT EXISTS (SELECT 1 FROM {prefix}sessions WHERE session_id=$3 AND cli_idle_minutes IS NOT NULL)",vec![Parameter::Text(sha256_hex(code.as_bytes())),Parameter::Time(now),Parameter::OptionalId(person.1)]).await?;
    let Some(row) = rows.pop() else {
        return Ok(StatusCode::GONE.into_response());
    };
    let scope = PermissionScope::action(action, Some((row.location_id, &row.target)));
    let (tx, context) = authorize_person(tx, (&context, person.0), &scope, NoAmbientGrant).await?;
    let Some(approve) = decision else {
        commit(tx).await?;
        return Ok(Json(row).into_response());
    };
    let (tx, changed) = if approve {
        query(tx,"UPDATE {prefix}publication_approvals SET approved_by=$2 WHERE flow_id=$1 AND approved_by IS NULL RETURNING flow_id",vec![Parameter::Id(row.flow_id),Parameter::Id(person.0)]).await?
    } else {
        query(tx,"DELETE FROM {prefix}publication_approvals WHERE flow_id=$1 AND approved_by IS NULL RETURNING flow_id",vec![Parameter::Id(row.flow_id)]).await?
    };
    if changed.is_empty() {
        return Ok(StatusCode::GONE.into_response());
    }
    commit(
        append_audit(
            tx,
            &context,
            (
                Uuid::new_v5(&row.flow_id, b"decision"),
                "snapshot.publish.decided",
            ),
            (
                json!(scope),
                json!(null),
                json!({"approved":approve,"code_hash":row.checkout.source.code_hash}),
            ),
        )
        .await?,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
