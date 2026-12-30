//! Worker enrollment uses a service key. Polls use only a session bearer.

use crate::api::_helpers::machine::workers;
use crate::api::models::MachineRelease;
use crate::api::types::PublicationTargets;
use axum::{Extension, Router, extract::DefaultBodyLimit, routing::post};
use dagnet_store::store::models::ControlStore;

pub fn worker_routes(
    release: MachineRelease,
    python_version: String,
    targets: PublicationTargets,
) -> Router<ControlStore> {
    Router::new()
        .nest(
            "/api/locations/{location_id}/targets/{target}/sandbox-workers",
            Router::new()
                .route("/sessions", post(workers::enroll))
                .route("/sessions/{session_id}/poll", post(workers::poll)),
        )
        .layer(Extension((release, python_version)))
        .layer(Extension(crate::api::types::RemoteProcesses::default()))
        .layer(Extension(targets))
        .layer(DefaultBodyLimit::max(
            dagnet_api::api::constants::BODY_BYTES,
        ))
}
