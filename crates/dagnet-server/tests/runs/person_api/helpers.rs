//! The fake host's reads: records of its own shape, so a route that answers with them shows it read through the host it was mounted with.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use axum::body::Body;
use axum::http::Request;
use axum::{Extension, Router};
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use dagnet_server::access::models::Action;
use dagnet_server::api::main::transport::person_read_routes::person_read_routes;
use dagnet_server::api::main::transport::run_listing_routes::run_listing_routes;
use dagnet_server::api::models::DefaultRole;
use dagnet_server::declarations::models::{JobDefinition, PublishedDeclarations};
use dagnet_server::declarations::types::{PublishedGroups, PublishedReadHost};
use dagnet_server::evidence::models::RunRecallScope;
use dagnet_server::node_states::models::{NoExtra, SnapshotCatalog, TargetView};
use dagnet_server::node_states::types::{CheckHost, NodeStateHost, TargetRead};
use dagnet_server::runs::models::RunEdgeRecord;
use dagnet_server::runs::types::{NodePaths, RunEventPage, RunReadHost};
use dagnet_server::scheduler::models::SensorEventChoice;
use dagnet_server::sensors::models::AssetSensor;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::{ControlStore, ControlTransaction, Parameter};
use tower::ServiceExt;
use uuid::Uuid;

use crate::runs::person_api::test_types::{FakeCheck, FakeEventPage};
use crate::runs::test_types::FakeHost;

impl RunReadHost for FakeHost {
    fn copy_run_page(runs: &[Self::Record]) -> Option<Vec<Self::Record>> {
        Some(runs.to_vec())
    }

    /// This host shows a selection only to the person who requested it.
    async fn shown_runs(
        transaction: ControlTransaction,
        principal: Uuid,
        _: (Uuid, &str, BTreeSet<String>),
        mut runs: Vec<Self::Record>,
    ) -> Result<(ControlTransaction, Vec<Self::Record>), ControlError> {
        let (transaction, rows) = dagnet_store::store::main::query::query(
            transaction,
            "SELECT name FROM {prefix}principals WHERE principal_id=$1",
            vec![Parameter::Id(principal)],
        )
        .await?;
        for record in &mut runs {
            if rows.first().and_then(|row| row["name"].as_str())
                != Some(&record.request_json.requested_by)
            {
                record.request_json.selection.clear();
            }
        }
        Ok((transaction, runs))
    }
    type Event = FakeEventPage;
    async fn run_events(
        transaction: ControlTransaction,
        scope: &RunRecallScope,
        (after, limit, types): RunEventPage<'_>,
    ) -> Result<(ControlTransaction, Vec<FakeEventPage>), ControlError> {
        let page = FakeEventPage {
            run: scope.run_id(),
            after,
            limit,
            types: types.to_vec(),
        };
        Ok((transaction, vec![page]))
    }
    type Output = Vec<String>;
    async fn run_output(
        transaction: ControlTransaction,
        _: &RunRecallScope,
    ) -> Result<(ControlTransaction, Vec<String>), ControlError> {
        Ok((transaction, Vec::new()))
    }
    fn output_summary(output: &Vec<String>) -> serde_json::Value {
        serde_json::json!({ "lines": output.len() })
    }
    async fn node_paths(
        transaction: ControlTransaction,
        _: BTreeMap<Uuid, BTreeSet<String>>,
    ) -> Result<(ControlTransaction, NodePaths), ControlError> {
        Ok((transaction, NodePaths::new()))
    }
    async fn run_edges(
        transaction: ControlTransaction,
        _: Uuid,
    ) -> Result<(ControlTransaction, Vec<RunEdgeRecord>), ControlError> {
        Ok((transaction, Vec::new()))
    }
}

impl NodeStateHost for FakeHost {
    type Record = FakeCheck;
    type State = String;
    type Extra = NoExtra;
    type Inputs = ();
    async fn read_target(
        _: &ControlStore,
        _: (Uuid, &str),
        _: Option<Arc<TargetView<Self>>>,
    ) -> Result<TargetRead<Self>, ControlError> {
        Ok((
            Arc::new(SnapshotCatalog::new(None, Vec::new(), ())),
            BTreeMap::new(),
            NoExtra {},
        ))
    }
}

impl CheckHost for FakeHost {
    type CheckResult = FakeCheck;
    type Evidence = serde_json::Value;
    async fn latest_checks(
        transaction: ControlTransaction,
        _: (Uuid, &str),
    ) -> Result<(ControlTransaction, Vec<FakeCheck>), ControlError> {
        Ok((transaction, Vec::new()))
    }
    async fn check_history(
        transaction: ControlTransaction,
        (_, _, check): (Uuid, &str, &str),
        limit: u32,
    ) -> Result<(ControlTransaction, Vec<FakeCheck>), ControlError> {
        let result = FakeCheck {
            check: check.to_owned(),
            limit,
        };
        Ok((transaction, vec![result]))
    }
    async fn check_evidence(
        _: &ControlStore,
        _: (&AuditContext, Uuid),
        _: (Uuid, &str, &str),
        _: Uuid,
    ) -> Result<Option<serde_json::Value>, ControlError> {
        Ok(None)
    }
    async fn run_check_evidence(
        _: &ControlStore,
        _: (&AuditContext, Uuid),
        _: ((Uuid, &str, Uuid), &str),
        _: DefaultRole,
    ) -> Result<Option<serde_json::Value>, ControlError> {
        Ok(None)
    }
}

impl PublishedReadHost for FakeHost {
    type Trigger = serde_json::Value;
    fn schedule(
        _: &serde_json::Value,
    ) -> Result<Option<dagnet_control::scheduler::models::Schedule>, ControlError> {
        Ok(None)
    }
    type Sensor = AssetSensor;
    async fn may_read_sources(
        transaction: ControlTransaction,
        _: Uuid,
        _: (Uuid, &str, BTreeSet<String>),
    ) -> Result<(ControlTransaction, bool), ControlError> {
        Ok((transaction, false))
    }
    async fn declarations(
        transaction: ControlTransaction,
        _: Uuid,
    ) -> Result<(ControlTransaction, PublishedDeclarations), ControlError> {
        Ok((transaction, PublishedDeclarations::default()))
    }
    type Work = ();
    type ShownWork = ();
    fn shown_work((): &()) {}
    type Variables = ();
    fn shown_settings(_: &JobDefinition<()>, _: bool) -> (BTreeMap<String, serde_json::Value>, ()) {
        (BTreeMap::new(), ())
    }
    async fn groups(
        transaction: ControlTransaction,
        _: Uuid,
    ) -> Result<(ControlTransaction, PublishedGroups<()>), ControlError> {
        Ok((transaction, PublishedGroups::new()))
    }
    async fn cursor_type(
        transaction: ControlTransaction,
        _: Uuid,
        _: &BTreeSet<String>,
    ) -> Result<(ControlTransaction, Option<String>), ControlError> {
        Ok((transaction, None))
    }
    type Trial = ();
    async fn sensor_trial(
        transaction: ControlTransaction,
        _: (Uuid, &str),
        _: (&str, &SensorEventChoice),
        _: Option<&str>,
    ) -> Result<(ControlTransaction, Result<(), String>), ControlError> {
        Ok((transaction, Err("the fake host has no sensors".into())))
    }
    type Connection = ();
    async fn connections(
        transaction: ControlTransaction,
        _: Vec<Parameter>,
    ) -> Result<(ControlTransaction, BTreeMap<Uuid, ()>), ControlError> {
        Ok((transaction, BTreeMap::new()))
    }
}

/// `path`'s status and JSON body from the person read routes mounted with the fake host, read by `principal` under `default_role`.
pub(crate) async fn read(
    store: &ControlStore,
    (principal, default_role): (Uuid, DefaultRole),
    path: &str,
) -> (u16, serde_json::Value) {
    let request = Request::get(path).body(Body::empty()).expect("request");
    let response = respond(store, (principal, default_role), request).await;
    let status = response.status().as_u16();
    let body = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("body");
    (
        status,
        serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null),
    )
}

/// The response of the person read routes mounted with the fake host to `request`, sent by `principal` under `default_role`.
pub(crate) async fn respond(
    store: &ControlStore,
    (principal, default_role): (Uuid, DefaultRole),
    request: Request<Body>,
) -> axum::response::Response {
    let context = AuditContext {
        actor: "reader".into(),
        granting_role: "viewer".into(),
        request_id: Uuid::now_v7(),
        ip_address: None,
    };
    let routes: Router =
        person_read_routes::<Action, FakeHost>()
            .merge(run_listing_routes::<Action, FakeHost>())
            .merge(
                dagnet_server::api::main::transport::run_page_routes::run_page_routes::<
                    Action,
                    FakeHost,
                >(),
            )
            .layer(Extension(
                None::<dagnet_server::run_output::models::OutputStore>,
            ))
            .layer(Extension(dagnet_server::api::models::RequestId(
                context.request_id,
            )))
            .with_state(store.clone())
            .layer(Extension(AuthenticatedPerson(principal, None)))
            .layer(Extension(default_role))
            .layer(Extension(context));
    routes.oneshot(request).await.expect("response")
}

impl dagnet_server::api::types::PersonApiHost for FakeHost {
    const TARGET_DOCUMENTS: &'static [&'static str] = &["discovered"];
}

impl dagnet_server::api::types::RunPageHost for FakeHost {
    type Block = dagnet_server::lost_runs::models::LostRunBlock;
    type Blocks = dagnet_server::lost_runs::models::LostRunBlocks;
    type Query = crate::runs::person_api::test_types::FakeFollow;
    type Cursor = i64;
    type Section = i64;
    type Page = serde_json::Value;

    fn cursors(query: Self::Query) -> (dagnet_server::api::models::StandaloneRunFollowQuery, i64) {
        (
            dagnet_server::api::models::StandaloneRunFollowQuery {
                events_after: Some(query.events_after),
                ..Default::default()
            },
            query.notes_after,
        )
    }

    async fn section(
        _: &ControlStore,
        _: (&AuditContext, Uuid),
        _: (Uuid, &str, Uuid),
        (after, _): (i64, DefaultRole),
    ) -> Result<Option<i64>, dagnet_api::api::errors::ApiError> {
        Ok(Some(after))
    }

    fn page(
        events: Vec<FakeEventPage>,
        notes: i64,
        output: dagnet_server::run_output::models::FollowedOutput,
    ) -> Self::Page {
        serde_json::json!({"events": events, "notes": notes, "output": output})
    }
}

/// `body` with a refusal's decision ID and wording masked, which change with each refusal and with the policy's words.
pub(crate) fn masked_refusal(mut body: serde_json::Value) -> serde_json::Value {
    let _ = body
        .as_object_mut()
        .filter(|fields| fields.contains_key("decision_id"))
        .map(|fields| {
            fields.insert("decision_id".into(), serde_json::json!("<decision>"));
            fields.insert("error".into(), serde_json::json!("<refusal>"))
        });
    body
}
