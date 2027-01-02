//! Project reads behind person authentication. Supply the problem and selection hosts as Arc extensions, plus server health and job concurrency caps.
use crate::access::types::RoleDescriptions;
use crate::acknowledgements::types::AcknowledgementHost;
use crate::api::_helpers::transport::asset_health::{health, problems};
use crate::api::_helpers::transport::asset_reads::{
    job, jobs, roles, sensor_events, snapshots, triggers,
};
use crate::api::_helpers::transport::asset_runs::run_node_changes;
use crate::api::_helpers::transport::asset_selection::{
    evaluate, past_runs, variables, vocabulary,
};
use crate::api::main::transport::discovered_route::discovered_route;
use crate::api::main::transport::run_listing_routes::run_listing_routes;
use crate::api::models::DefaultRole;
use crate::api::types::{PersonAction, ProjectReadHost};
use crate::changes::models::{ChangeTopic, TargetReads};
use crate::problems::types::RecentReports;
use crate::runs::types::{RunHost, SelectionHost};
use axum::{Router, routing::get};
use dagnet_auth::access::types::AmbientGrant;
use dagnet_store::store::models::ControlStore;

pub fn project_read_routes<
    A: PersonAction + RoleDescriptions + AcknowledgementHost,
    H: ProjectReadHost,
    S: SelectionHost,
>() -> Router<ControlStore>
where
    DefaultRole: AmbientGrant<A>,
    <H as RunHost>::Record: serde::Serialize,
    H::RunNodes: serde::Serialize,
    H::Trigger: Sync,
{
    Router::new()
        .route(
            "/api/control/locations/{location_id}/targets/{target}/jobs",
            get(jobs::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/snapshots",
            get(snapshots::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/triggers",
            get(triggers::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/jobs/{job_key}",
            get(job::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/sensors/{name}/events",
            get(sensor_events::<A, H>),
        )
        .route(
            "/api/admin/locations/{location_id}/targets/{target}/roles",
            get(roles::<A>),
        )
        .route("/api/control/platform/problems", get(problems::<A, H>))
        .route(
            "/api/control/locations/{location_id}/targets/{target}/health",
            get(health::<A, H>).layer(axum::Extension(std::sync::Arc::new(TargetReads::<
                (),
                RecentReports<H::Report>,
            >::new(&[
                ChangeTopic::LocationHealth,
                ChangeTopic::WarehouseSync,
                ChangeTopic::Snapshot,
            ])))),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/selection",
            get(evaluate::<A, S>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/selection/vocabulary",
            get(vocabulary::<A, S>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/selection/variables",
            get(variables::<A, S>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/selection/runs",
            get(past_runs::<A, S>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/node-changes",
            get(run_node_changes::<A, H>),
        )
        .merge(run_listing_routes::<A, H>())
        .merge(discovered_route::<A>())
}
