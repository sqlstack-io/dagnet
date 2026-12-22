//! Local development has no publisher endpoint. Its child supplies the same bundle and graph.
use crate::api::_helpers::transport::publications::finish;
use dagnet_store::snapshots::{
    constants::DEFAULT,
    main::{publication_status::publication_status, request_publication::request_publication},
    models::{Source, Target},
};
use dagnet_store::store::{errors::ControlError, models::ControlStore};
use serde_json::Value;
use uuid::Uuid;

pub async fn publish_development(
    store: &ControlStore,
    target: &Target,
    (source, graph): (&Source, Value),
) -> Result<(Uuid, i64), ControlError> {
    let id = request_publication(store, target, DEFAULT, source).await?;
    if let Some(generation) = finish(store, (target, DEFAULT, id), Ok(graph)).await? {
        return Ok((id, generation));
    }
    let message = publication_status(store, target, DEFAULT, id)
        .await?
        .and_then(|row| row["error"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "Could not publish the development snapshot".into());
    Err(ControlError::Invalid(message))
}
