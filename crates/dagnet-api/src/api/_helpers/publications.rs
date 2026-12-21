//! A session can publish named branches. Only a confirmed deployment can advance default.

use crate::api::errors::ApiError;
use crate::api::models::{PublicationAccess, PublicationRole};
use crate::api::types::BundleStorage;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use dagnet_control::publication::constants::DEFAULT;
use dagnet_control::publication::main::{
    complete_publication::complete_publication, current_generation::current_generation,
    pending_publication::pending_publication, publication_status::publication_status,
    request_publication::request_publication,
};
use dagnet_control::publication::models::{Source, Target};
use dagnet_store::store::models::ControlStore;
use dagnet_store::store::types::Row;
use serde_json::Value;
use uuid::Uuid;

pub(crate) async fn probe(
    Path((name, digest, size)): Path<(String, String, i64)>,
    access: Option<Extension<PublicationAccess>>,
    Extension(storage): Extension<BundleStorage>,
) -> Result<Json<bool>, ApiError> {
    let target = publisher(access, &name)?;
    target.key(&name)?;
    Ok(Json(storage(&digest, size, None)?.is_some()))
}

pub(crate) async fn upload(
    Path((name, digest, size)): Path<(String, String, i64)>,
    access: Option<Extension<PublicationAccess>>,
    Extension(storage): Extension<BundleStorage>,
    bytes: Bytes,
) -> Result<Json<bool>, ApiError> {
    let target = publisher(access, &name)?;
    target.key(&name)?;
    Ok(Json(storage(&digest, size, Some(bytes))?.is_some()))
}

pub(crate) async fn submit(
    (State(store), Extension(storage)): (State<ControlStore>, Extension<BundleStorage>),
    Path(name): Path<String>,
    access: Option<Extension<PublicationAccess>>,
    Json(mut source): Json<Source>,
) -> Result<Json<Uuid>, ApiError> {
    let target = publisher(access, &name)?;
    target.key(&name)?;
    (source.uri, source.etag) =
        storage(&source.code_hash, source.size, None)?.ok_or_else(|| {
            dagnet_store::store::errors::ControlError::Invalid(
                "Upload the snapshot bundle before requesting compilation".into(),
            )
        })?;
    Ok(Json(
        request_publication(&store, &target, &name, &source).await?,
    ))
}

pub(crate) async fn status(
    State(store): State<ControlStore>,
    Path((name, id)): Path<(String, Uuid)>,
    access: Option<Extension<PublicationAccess>>,
) -> Result<Json<Option<Row>>, ApiError> {
    let target = publisher(access, &name)?;
    Ok(Json(publication_status(&store, &target, &name, id).await?))
}

pub(crate) async fn current(
    State(store): State<ControlStore>,
    Path(name): Path<String>,
    access: Option<Extension<PublicationAccess>>,
) -> Result<Json<Option<Row>>, ApiError> {
    let Some(Extension(PublicationAccess {
        target,
        role: PublicationRole::Session,
    })) = access
    else {
        return Err(denied());
    };
    Ok(Json(current_generation(&store, &target, &name).await?))
}

pub(crate) async fn pending(
    State(store): State<ControlStore>,
    access: Option<Extension<PublicationAccess>>,
) -> Result<Json<Option<Row>>, ApiError> {
    let target = location(access)?;
    Ok(Json(pending_publication(&store, &target).await?))
}

pub(crate) async fn complete(
    State(store): State<ControlStore>,
    Path((name, id)): Path<(String, Uuid)>,
    access: Option<Extension<PublicationAccess>>,
    Json(outcome): Json<Result<Value, String>>,
) -> Result<Json<Option<i64>>, ApiError> {
    let target = location(access)?;
    let result = outcome.as_ref().map_err(String::as_str);
    Ok(Json(
        complete_publication(&store, &target, (&name, id), result).await?,
    ))
}

fn location(access: Option<Extension<PublicationAccess>>) -> Result<Target, ApiError> {
    let Some(Extension(PublicationAccess {
        target,
        role: PublicationRole::Location,
    })) = access
    else {
        return Err(denied());
    };
    Ok(target)
}

pub(crate) fn publisher(
    access: Option<Extension<PublicationAccess>>,
    name: &str,
) -> Result<Target, ApiError> {
    let Some(Extension(PublicationAccess { target, role })) = access else {
        return Err(denied());
    };
    match role {
        PublicationRole::Session if name != DEFAULT => Ok(target),
        PublicationRole::Deploy if name == DEFAULT => Ok(target),
        _ => Err(denied()),
    }
}

fn denied() -> ApiError {
    ApiError {status: StatusCode::FORBIDDEN,message:"Snapshot access denied. Publishing default requires confirmation or a deploy credential.".into(),decision_id:None,code:None,field:None,cause:None}
}
