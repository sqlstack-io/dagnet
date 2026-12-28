use crate::proxy::test_types::{Host, Work};
use axum::{Extension, Router, extract::Path, routing::get};
use chrono::{DateTime, Utc};
use dagnet_auth::credentials::models::{AuditContext, TokenIdentity};
use dagnet_server::{
    api::{
        main::machine::{
            machine_routes::machine_routes, require_location::require_location,
            require_task_process::require_task_process, work_poll::work_poll,
        },
        models::{DefaultRole, MachineRelease, NodeStatusUpdate},
        types::{ChangeWatch, TaskProcessTokenRead},
    },
    platform::{
        main::work::claim_location_work::claim_location_work, models::StoredLocationWork,
        types::WorkRecord,
    },
    run_output::types::OutputProgress,
};
use dagnet_store::store::{
    errors::ControlError,
    models::{ChangeKey, ControlStore, ControlTransaction},
};
use uuid::Uuid;

pub(crate) fn routes(store: &ControlStore) -> Router<ControlStore> {
    let release = MachineRelease {
        product: "SQLBuild",
        header: "x-sqlbuild-version",
        version: || Some("0.0.0-test"),
    };
    let routes = Router::new()
        .route(
            "/api/locations/{location_id}/health",
            get(
                |Path(id): Path<Uuid>, Extension(identity): Extension<TokenIdentity>| async move {
                    require_location(&identity, id)
                },
            ),
        )
        .route(
            "/api/locations/{location_id}/targets/{target}/runs",
            get(
                |Path((id, _)): Path<(Uuid, String)>,
                 Extension(identity): Extension<TokenIdentity>| async move {
                    require_location(&identity, id)
                },
            ),
        )
        .route(
            "/api/runs/{run_id}/execution",
            get(
                |Path(id): Path<Uuid>, Extension(identity): Extension<TokenIdentity>| async move {
                    require_task_process(&identity, id).map(axum::Json)
                },
            ),
        )
        .route(
            "/api/locations/{location_id}/work/poll",
            work_poll(|store, id, poll| async move {
                claim_location_work::<Work>(&store, id, &poll).await
            }),
        );
    machine_routes::<Host, Host, Host, Work>(store, release, routes)
}
impl WorkRecord for Work {
    const KINDS: &'static [&'static str] = &["check_connection"];
    fn expires_at(&self) -> DateTime<Utc> {
        self.expires_at
    }
    fn lease_seconds(&self) -> i64 {
        60
    }
    fn location_id(&self) -> Uuid {
        self.request_json.location_id
    }
    fn progress_target(&self) -> Result<&str, ControlError> {
        Ok(&self.request_json.target)
    }
    fn completed_claim(&self) -> Option<Uuid> {
        None
    }
    async fn close_stalled(
        _: ControlTransaction,
        _: &StoredLocationWork<Self>,
    ) -> Result<ControlTransaction, ControlError> {
        unreachable!("fresh work")
    }
    async fn fail_stalled(
        transaction: ControlTransaction,
        _: (Uuid, &str),
    ) -> Result<ControlTransaction, ControlError> {
        Ok(transaction)
    }
}
impl TaskProcessTokenRead for Host {
    async fn authenticate(&self, _: &str) -> Result<Option<TokenIdentity>, ControlError> {
        unreachable!("no reserved reader")
    }
}
impl OutputProgress for Host {
    const NOTIFICATIONS: &'static str = "runs";
    fn progress(id: Uuid) -> ChangeKey {
        ChangeKey(format!("run:{id}"))
    }
}
impl ChangeWatch for Host {
    type Topic = String;
    type Cache = tokio::sync::broadcast::Sender<NodeStatusUpdate>;
    async fn watch(
        cache: &Self::Cache,
        _: (Uuid, &str),
    ) -> Result<(tokio::sync::broadcast::Receiver<NodeStatusUpdate>, Self), ControlError> {
        Ok((cache.subscribe(), Host))
    }
    async fn authorize_listing(
        tx: ControlTransaction,
        credentials: (&AuditContext, Uuid),
        scope: (Uuid, &str),
        role: DefaultRole,
    ) -> Result<ControlTransaction, ControlError> {
        dagnet_server::access::main::authorize_listing::authorize_listing::<crate::actions::Action>(
            tx,
            credentials,
            scope,
            role,
        )
        .await
        .map(|(tx, _)| tx)
    }
    fn visible_topic(topic: String, _: Uuid, _: bool) -> Option<String> {
        Some(topic)
    }
    async fn holds_view(
        _: &ControlStore,
        _: Uuid,
        _: (Uuid, &str),
        _: DefaultRole,
    ) -> Result<bool, ControlError> {
        unreachable!("no change subscriber")
    }
}

use dagnet_store::store::{
    main::{begin::begin, commit::commit, query::query},
    models::{Parameter, TransactionMode},
};
pub(crate) async fn queue(store: &ControlStore, location: Uuid, session: Uuid, request: Uuid) {
    let tx = begin(store, TransactionMode::Write).await.expect("write");
    let now = tx.now;
    let (tx,_)=query(tx,"INSERT INTO dgn_location_instances(instance_id,location_id,target,last_seen_at,health_json) VALUES ($1,$2,'orders',$3,'{}')",vec![Parameter::Id(session),Parameter::Id(location),Parameter::Time(now)]).await.expect("register instance");
    let (tx,_)=query(tx,"INSERT INTO dgn_location_work(request_id,location_id,target,snapshot_id,generation,request_json,requested_by,requested_at,expires_at) SELECT $1,location_id,target,snapshot_id,generation,$2,'admin',$3,$4 FROM dgn_snapshots WHERE location_id=$5",vec![Parameter::Id(request),Parameter::Json(serde_json::json!({"location_id":location,"target":"orders","work":{"kind":"check_connection"}})),Parameter::Time(now),Parameter::Time(now+chrono::Duration::hours(1)),Parameter::Id(location)]).await.expect("queue work");
    commit(tx).await.expect("queued");
}
pub(crate) async fn check_in(store: &ControlStore, session: Uuid) {
    let tx = begin(store, TransactionMode::Write).await.expect("write");
    let now = tx.now;
    let (tx, _) = query(
        tx,
        "UPDATE dgn_location_instances SET last_seen_at=$1 WHERE instance_id=$2",
        vec![Parameter::Time(now), Parameter::Id(session)],
    )
    .await
    .expect("heartbeat");
    commit(tx).await.expect("checked in");
}
