//! `dgn server`'s reads of its published jobs, triggers and snapshots; mount behind the person sign-in middleware.
use crate::api::_helpers::transport::asset_reads::node_code;
use crate::api::main::transport::person_read_routes::person_read_routes;
use crate::api::main::transport::project_read_routes::project_read_routes;
use crate::scheduler::models::AssetRunHost;
use axum::Extension;
use axum::{Router, routing::get};
use dagnet_store::store::models::ControlStore;
use std::sync::Arc;

pub fn standalone_read_routes() -> Router<ControlStore> {
    Router::new()
        .route(
            "/api/control/locations/{location_id}/targets/{target}/snapshot-names",
            get(crate::api::_helpers::transport::asset_reads::snapshot_names),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/snapshot-names/{name}",
            get(crate::api::_helpers::transport::asset_reads::named_project),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/snapshot-names/{name}/nodes/{node_key}",
            get(crate::api::_helpers::transport::asset_reads::named_node),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/snapshot-names/{name}/selection",
            get(crate::api::_helpers::transport::asset_reads::named_selection),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/publication-groups",
            get(crate::api::_helpers::transport::asset_reads::publication_groups),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/publication-history",
            get(crate::api::_helpers::transport::asset_reads::publication_history),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/nodes/{node_key}/code",
            get(node_code),
        )
        .merge(
            project_read_routes::<crate::access::models::Action, AssetRunHost, AssetRunHost>()
                .layer(Extension(Arc::new(AssetRunHost))),
        )
        .merge(person_read_routes::<
            crate::access::models::Action,
            crate::scheduler::models::AssetRunHost,
        >())
        .merge(
            crate::api::main::transport::republish_routes::republish_routes::<
                crate::scheduler::models::AssetRunHost,
            >(),
        )
}
