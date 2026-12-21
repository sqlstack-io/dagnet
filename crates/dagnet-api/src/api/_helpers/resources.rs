//! A worker may only change its own leases. Only a dispatcher can submit work.

use crate::api::errors::ApiError;
use crate::api::models::ResourcePrincipal;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use dagnet_control::resources::main::{
    claim_task::claim_task, enqueue_task::enqueue_task, finish_task::finish_task,
    heartbeat::heartbeat, task_status::task_status,
};
use dagnet_control::resources::models::{ClaimedTask, Completion, Heartbeat, QueuedTask};
use dagnet_store::store::models::ControlStore;
use uuid::Uuid;

pub(crate) async fn report(
    State(store): State<ControlStore>,
    Path(id): Path<Uuid>,
    principal: Option<Extension<ResourcePrincipal>>,
    Json(body): Json<Heartbeat>,
) -> Result<StatusCode, ApiError> {
    if worker_pool(principal, id)? != body.pool || body.worker_id != id {
        return Err(denied());
    }
    heartbeat(&store, &body).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn claim(
    State(store): State<ControlStore>,
    Path(id): Path<Uuid>,
    principal: Option<Extension<ResourcePrincipal>>,
) -> Result<Json<Option<ClaimedTask>>, ApiError> {
    let pool = worker_pool(principal, id)?;
    Ok(Json(claim_task(&store, (id, &pool)).await?))
}

pub(crate) async fn finish(
    State(store): State<ControlStore>,
    Path(id): Path<Uuid>,
    principal: Option<Extension<ResourcePrincipal>>,
    Json(body): Json<Completion>,
) -> Result<StatusCode, ApiError> {
    let pool = worker_pool(principal, id)?;
    if body.claim.worker_id != id {
        return Err(denied());
    }
    finish_task(&store, (&body.claim, &pool, body.outcome)).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn status(
    State(store): State<ControlStore>,
    Path(id): Path<Uuid>,
    principal: Option<Extension<ResourcePrincipal>>,
) -> Result<Json<String>, ApiError> {
    let Some(Extension(ResourcePrincipal::Dispatcher { pool })) = principal else {
        return Err(denied());
    };
    task_status(&store, (id, &pool))
        .await?
        .map(Json)
        .ok_or_else(denied)
}

pub(crate) async fn enqueue(
    State(store): State<ControlStore>,
    principal: Option<Extension<ResourcePrincipal>>,
    Json(body): Json<QueuedTask>,
) -> Result<StatusCode, ApiError> {
    if !matches!(principal, Some(Extension(ResourcePrincipal::Dispatcher{pool})) if pool == body.pool)
    {
        return Err(denied());
    }
    enqueue_task(&store, &body).await?;
    Ok(StatusCode::ACCEPTED)
}

fn worker_pool(
    principal: Option<Extension<ResourcePrincipal>>,
    id: Uuid,
) -> Result<String, ApiError> {
    match principal {
        Some(Extension(ResourcePrincipal::Worker { worker_id, pool })) if worker_id == id => {
            Ok(pool)
        }
        _ => Err(denied()),
    }
}

fn denied() -> ApiError {
    ApiError {
        status: StatusCode::FORBIDDEN,
        message: "Resource access denied".into(),
        decision_id: None,
        code: None,
        field: None,
        cause: None,
    }
}
