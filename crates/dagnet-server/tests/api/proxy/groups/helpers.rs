//! A published job group of two jobs, and its members ended as their worker reports them.

use chrono::{Duration, Utc};
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_server::runs::models::RunOutcome;
use dagnet_server::scheduler::models::AssetClaim;
use dagnet_store::store::models::ControlStore;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Two jobs, the second checking what the first builds, and a group of both on a schedule; `group` replaces the group's declaration.
pub(crate) fn graph(group: &Value) -> Value {
    json!({"Ok":{
        "nodes":[{"id":"asset:orders","kind":"asset"},{"id":"asset:returns","kind":"asset"},{"id":"check:counted","kind":"check"}],
        "edges":[{"from_id":"asset:orders","to_id":"check:counted"}],
        "jobs":{
            "orders_only_job":{"description":"Build orders and returns","selection":["asset:orders","asset:returns"]},
            "counted_job":{"description":"Check orders","selection":["check:counted"]}
        },
        "job_groups":{"nightly_job_group":group},
        "schedules":{"nightly_job_group":{"description":"Nightly", "job_key":"nightly_job_group",
            "starts_at":Utc::now()-Duration::minutes(2),
            "schedule":{"kind":"cron","expression":"* * * * *","timezone":"UTC"}}}
    }})
}

/// End claimed `claim` with each of its nodes as `nodes` says, failed when one failed, as the lease holder watching its worker reports it.
pub(crate) async fn end(
    session: (&ControlStore, &SchedulerLease),
    claim: &AssetClaim,
    nodes: &[(&str, RunOutcome)],
) {
    let nodes: BTreeMap<String, RunOutcome> = nodes
        .iter()
        .map(|(key, outcome)| ((*key).to_owned(), *outcome))
        .collect();
    let failed = nodes.values().any(|outcome| *outcome == RunOutcome::Failed);
    let outcome = [RunOutcome::Success, RunOutcome::Failed][usize::from(failed)];
    claim
        .progress(session, None, "", &BTreeMap::new())
        .await
        .expect("start the run");
    claim
        .progress(session, Some(outcome), "", &nodes)
        .await
        .expect("end the run");
}

/// A location with a person, a publication route and a publisher's token, which publishes the jobs `graph` declares.
pub(crate) struct Published {
    pub(crate) location_id: uuid::Uuid,
    pub(crate) context: dagnet_auth::credentials::models::AuditContext,
    pub(crate) administrator: uuid::Uuid,
    routes: axum::Router,
    bearer: String,
    grant: dagnet_server::api::models::PublicationGrant,
}

impl Published {
    /// Sets up the location `orders` in `store`, with its source uploaded once.
    pub(crate) async fn new(store: &ControlStore) -> Self {
        use dagnet_auth::credentials::{
            main::tokens::issue_token::issue_token, models::CredentialScope,
        };
        let context = dagnet_auth::credentials::models::AuditContext {
            actor: "orders-admin".into(),
            granting_role: "admin".into(),
            request_id: uuid::Uuid::now_v7(),
            ip_address: None,
        };
        let administrator = dagnet_auth::access::main::people::bootstrap_user::bootstrap_user(
            store,
            &context,
            "orders-admin",
        )
        .await
        .expect("administrator");
        let location_id = crate::location_helpers::create_location(store, "orders", "orders-admin")
            .await
            .expect("location");
        let token = issue_token(
            store,
            &crate::proxy::helpers::owner(),
            CredentialScope::Location { location_id },
            Utc::now() + Duration::hours(1),
        )
        .await
        .expect("token");
        let root = tempfile::tempdir().expect("artifacts").keep();
        let objects = dagnet_server::run_output::main::open_output_store::open_output_store(
            format!("file://{}", root.display()),
            None,
        )
        .expect("objects");
        let release = dagnet_server::api::models::MachineRelease {
            product: "DagNet",
            header: "x-dagnet-version",
            version: || Some("test"),
        };
        let targets = [(
            "dev".into(),
            dagnet_server::api::models::PublicationStore {
                objects,
                allow_named_snapshots: false,
            },
        )];
        let routes = dagnet_server::api::main::transport::publication_routes::publication_routes(
            store,
            release,
            std::sync::Arc::new(targets.into()),
        )
        .with_state(store.clone());
        let published = Self {
            location_id,
            context,
            administrator,
            routes,
            bearer: token.bearer,
            grant: dagnet_server::api::models::PublicationGrant {
                location_id,
                target: "dev".into(),
                scheduled: true,
            },
        };
        let digest = dagnet_core::digest::main::sha256_hex::sha256_hex(b"orders");
        let uploaded = published
            .send(
                axum::http::Request::put(format!(
                    "/api/v1/locations/{location_id}/targets/dev/snapshots/default/bundles/{digest}/6"
                ))
                .extension(published.grant.clone())
                .body(axum::body::Body::from("orders"))
                .expect("request"),
            )
            .await;
        assert_eq!(uploaded, (200, json!(true)));
        published
    }

    async fn send(&self, request: axum::http::Request<axum::body::Body>) -> (u16, Value) {
        use tower::ServiceExt;
        let response = self.routes.clone().oneshot(request).await.expect("route");
        let status = response.status().as_u16();
        let bytes = axum::body::to_bytes(response.into_body(), 65536)
            .await
            .expect("body");
        (status, serde_json::from_slice(&bytes).expect("JSON reply"))
    }

    /// Publishes `graph(group)`; the generation it published, or null when the server refused it.
    pub(crate) async fn publish(&self, group: &Value) -> Value {
        let submit = format!(
            "/api/v1/locations/{}/targets/dev/snapshots/default/requests",
            self.location_id
        );
        let digest = dagnet_core::digest::main::sha256_hex::sha256_hex(b"orders");
        let source = json!({"code_hash":digest,"env_hash":"b".repeat(64),"size":6,"uri":"file:///ignored","dirty":false});
        let (status, id) = self
            .send(
                axum::http::Request::post(&submit)
                    .header("content-type", "application/json")
                    .extension(self.grant.clone())
                    .body(axum::body::Body::from(source.to_string()))
                    .expect("request"),
            )
            .await;
        assert_eq!(status, 200, "{id}");
        self.send(
            axum::http::Request::post(format!("{submit}/{}", id.as_str().expect("id")))
                .header("authorization", format!("Bearer {}", self.bearer))
                .header("x-dagnet-version", "test")
                .header("content-type", "application/json")
                .body(axum::body::Body::from(graph(group).to_string()))
                .expect("request"),
        )
        .await
        .1
    }
}
