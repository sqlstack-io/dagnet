//! `dgn server` as the host of the shared person routes: its bootstrap, settings and change feed.
use crate::bindings::models::{StandaloneFacts, StandaloneWatch};
use axum::Extension;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_server::access::main::{
    authorize_listing::authorize_listing, person_holds_view::person_holds_view,
    read_person_access::read_person_access,
};
use dagnet_server::access::models::{Action, PersonAccess};
use dagnet_server::acknowledgements::models::AttentionSnooze;
use dagnet_server::api::constants::{CHANGE_PROBE_DEADLINE, CHANGE_PROBE_INTERVAL};
use dagnet_server::api::models::ChangeFeed;
use dagnet_server::api::models::{
    DefaultRole, LoginMode, NodeStatusUpdate, ServerRetention, ServerSettings,
};
use dagnet_server::changes::main::visible_topic::visible_topic;
use dagnet_server::changes::models::ChangeTopic;
use dagnet_server::changes::types::ChangeMessage;
use dagnet_server::health::models::InstallationRecord;
use dagnet_server::node_states::main::start_node_states::start_node_states;
use dagnet_server::node_states::main::watch_node_states::watch_node_states;
use dagnet_server::node_states::models::NodeStateCache;
use dagnet_server::scheduler::models::AssetRunHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{
    relay_changes::relay_changes, subscribe_changes::subscribe_changes,
};
use dagnet_store::store::models::{ControlStore, ControlTransaction};
use uuid::Uuid;

impl dagnet_server::api::types::ServerConfiguration for StandaloneFacts {
    type LocationState = serde_json::Value;
    type RunFailure = serde_json::Value;
    type PersonAccess = PersonAccess;
    async fn bootstrap(
        self,
        store: &ControlStore,
        principal: Uuid,
        default_role: DefaultRole,
    ) -> Result<(String, Option<PersonAccess>), ControlError> {
        let access = read_person_access(store, principal, default_role).await?;
        Ok((env!("CARGO_PKG_VERSION").into(), access))
    }
    fn settings(
        self,
        _store: &ControlStore,
        login_mode: LoginMode,
        installation: InstallationRecord,
    ) -> ServerSettings {
        ServerSettings {
            version: env!("CARGO_PKG_VERSION").into(),
            login_mode,
            scheduler: self.scheduler,
            installation,
            retention: ServerRetention {
                audit_days: None,
                statistics_days: None,
                snapshots_kept: None,
                run_log_days: Some(self.run_output_days),
                run_logs_kept: None,
                state_history_versions: None,
                platform_alert_days: None,
                heartbeat_days: Some(i64::from(self.control_retention.heartbeat_days)),
                location_health_days: None,
                sensor_evaluation_days: None,
                run_summary_days: Some(i64::from(self.control_retention.run_summary_days)),
                scheduler_event_days: Some(i64::from(self.control_retention.scheduler_event_days)),
            },
        }
    }
}

impl dagnet_server::api::types::ChangeWatch for StandaloneWatch {
    type Topic = ChangeTopic;
    type Cache = NodeStateCache<AssetRunHost>;
    async fn watch(
        cache: &NodeStateCache<AssetRunHost>,
        scope: (Uuid, &str),
    ) -> Result<(tokio::sync::broadcast::Receiver<NodeStatusUpdate>, Self), ControlError> {
        let (updates, watch) = watch_node_states(cache, scope).await?;
        Ok((updates, Self { _watch: watch }))
    }
    async fn authorize_listing(
        transaction: ControlTransaction,
        credentials: (&AuditContext, Uuid),
        scope: (Uuid, &str),
        role: DefaultRole,
    ) -> Result<ControlTransaction, ControlError> {
        let (transaction, _) =
            authorize_listing::<Action>(transaction, credentials, scope, role).await?;
        Ok(transaction)
    }
    fn visible_topic(topic: ChangeTopic, location_id: Uuid, person: bool) -> Option<String> {
        visible_topic(topic, location_id, person)
    }
    /// Standalone adds publication generations only. Its projection is identical for all viewers.
    async fn run_delta(
        &self,
        store: &ControlStore,
        (principal, _): (Uuid, DefaultRole),
        scope: (Uuid, &str),
        run: (
            Uuid,
            &tokio::sync::broadcast::Receiver<ChangeMessage>,
            &dagnet_server::runs::models::RunView,
        ),
    ) -> Result<Option<serde_json::Value>, ControlError> {
        use dagnet_server::node_states::main::shared_run_delta::shared_run_delta;
        use dagnet_server::runs::main::history::run_delta::run_delta;
        use dagnet_server::runs::types::RunReadHost;
        use dagnet_store::store::main::{begin::begin, commit::commit};
        use dagnet_store::store::models::TransactionMode;
        shared_run_delta(&self._watch, run, async {
            let tx = begin(store, TransactionMode::Read).await?;
            let (tx, rows, mut delta) = run_delta::<AssetRunHost>(tx, scope, run.0, run.2).await?;
            let (tx, rows) = AssetRunHost::shown_runs(
                tx,
                principal,
                (scope.0, scope.1, Default::default()),
                rows,
            )
            .await?;
            commit(tx).await?;
            delta["runs"] = serde_json::json!(rows);
            Ok(delta)
        })
        .await
        .map(Some)
    }
    async fn holds_view(
        store: &ControlStore,
        principal: Uuid,
        scope: (Uuid, &str),
        role: DefaultRole,
    ) -> Result<bool, ControlError> {
        person_holds_view(store, principal, scope, role).await
    }
}

/// `people` with the change feed the store's committed changes reach through `roles`, the server's facts, and `snooze`, read from `[server] attention_snooze`; the relay's role ends when `stopped` turns true, since the relay never ends by itself and the server waits for every role.
pub(crate) async fn person_layers(
    people: axum::Router<ControlStore>,
    store: &ControlStore,
    (roles, stopped): (
        &mut tokio::task::JoinSet<Result<(), ControlError>>,
        tokio::sync::watch::Receiver<bool>,
    ),
    (facts, snooze): (StandaloneFacts, Option<&str>),
) -> Result<axum::Router<ControlStore>, ControlError> {
    let snooze = match snooze {
        Some(text) => AttentionSnooze::parse(text).map_err(|error| match error {
            ControlError::Invalid(message) => ControlError::Invalid(format!("[server] {message}")),
            other => other,
        })?,
        None => AttentionSnooze::default(),
    };
    let (changes, listener) = subscribe_changes::<ChangeMessage>(store).await?;
    let (states, refreshing) = start_node_states::<AssetRunHost>(store, &changes);
    let relay = relay_changes(
        store.clone(),
        (listener, changes.clone()),
        (
            (CHANGE_PROBE_INTERVAL, CHANGE_PROBE_DEADLINE),
            ChangeMessage::Resync,
        ),
    );
    let mut stopping = stopped.clone();
    roles.spawn(async move {
        tokio::select! {
            relayed = relay => relayed,
            () = refreshing => Ok(()),
            _ = stopping.wait_for(|stop| *stop) => Ok(()),
        }
    });
    let feed = ChangeFeed {
        sender: changes,
        stopped,
        browser: super::sign_in::PAGE.browser,
    };
    Ok(people
        .layer(Extension(feed))
        .layer(Extension(facts))
        .layer(Extension(states))
        .layer(Extension(snooze)))
}
