//! Typed OIDC endpoints, and ID tokens that keep every claim for the configured groups claim.

use openidconnect::{EndpointMaybeSet, EndpointNotSet, EndpointSet};

pub(crate) type ReadCache<K, V> = (
    axum::Extension<std::sync::Arc<crate::changes::models::TargetReads<K, V>>>,
    Option<axum::Extension<crate::api::models::ChangeFeed<crate::changes::models::ChangeTopic>>>,
);

pub type WorkerDispatch = (
    tokio::sync::watch::Receiver<Option<dagnet_control::scheduler::models::SchedulerLease>>,
    crate::declarations::models::ServerJobConcurrencyCaps,
    Option<String>,
);

pub(crate) type RemoteProcesses = std::sync::Arc<
    std::sync::Mutex<std::collections::HashMap<uuid::Uuid, crate::api::models::RemoteProcess>>,
>;

pub type OidcClient = openidconnect::core::CoreClient<
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointMaybeSet,
    EndpointMaybeSet,
>;

pub type OidcIdToken = openidconnect::IdToken<
    crate::api::models::OidcExtraClaims,
    openidconnect::core::CoreGenderClaim,
    openidconnect::core::CoreJweContentEncryptionAlgorithm,
    openidconnect::core::CoreJwsSigningAlgorithm,
>;

/// Host redaction for refusal messages before they reach the server log.
pub type RedactText = fn(&str) -> String;

/// Read the location, target and compiler release from the host's snapshot.
pub type SnapshotMetadata<T> = fn(&T) -> (uuid::Uuid, &str, &str);

/// A host holds the target watched until the stream drops. It owns the topic names and the view grant over its current nodes.
pub trait ChangeWatch: Sized + Send + Sync + 'static {
    type Topic: std::fmt::Debug + Clone + Send + Sync + 'static;
    type Cache: Clone + Send + Sync + 'static;
    fn watch(
        cache: &Self::Cache,
        scope: (uuid::Uuid, &str),
    ) -> impl Future<
        Output = Result<
            (
                tokio::sync::broadcast::Receiver<crate::api::models::NodeStatusUpdate>,
                Self,
            ),
            dagnet_store::store::errors::ControlError,
        >,
    > + Send;
    fn authorize_listing(
        transaction: dagnet_store::store::models::ControlTransaction,
        credentials: (&dagnet_auth::credentials::models::AuditContext, uuid::Uuid),
        scope: (uuid::Uuid, &str),
        role: crate::api::models::DefaultRole,
    ) -> impl Future<
        Output = Result<
            dagnet_store::store::models::ControlTransaction,
            dagnet_store::store::errors::ControlError,
        >,
    > + Send;
    fn visible_topic(topic: Self::Topic, location_id: uuid::Uuid, person: bool) -> Option<String>;
    /// Return only fields this person can see. Other hosts keep topic-only notifications.
    fn run_delta(
        &self,
        _store: &dagnet_store::store::models::ControlStore,
        _reader: (uuid::Uuid, crate::api::models::DefaultRole),
        _scope: (uuid::Uuid, &str),
        _run: (
            uuid::Uuid,
            &tokio::sync::broadcast::Receiver<crate::api::models::ChangeMessage<Self::Topic>>,
            &crate::runs::models::RunView,
        ),
    ) -> impl Future<
        Output = Result<Option<serde_json::Value>, dagnet_store::store::errors::ControlError>,
    > + Send {
        std::future::ready(Ok(None))
    }
    fn holds_view(
        store: &dagnet_store::store::models::ControlStore,
        principal: uuid::Uuid,
        scope: (uuid::Uuid, &str),
        role: crate::api::models::DefaultRole,
    ) -> impl Future<Output = Result<bool, dagnet_store::store::errors::ControlError>> + Send;
}

/// Only heartbeat and start reports may use the reserved token lookup.
pub trait RunProcessTokenRead: Clone + Send + Sync + 'static {
    fn authenticate(
        &self,
        token: &str,
    ) -> impl Future<
        Output = Result<
            Option<dagnet_auth::credentials::models::TokenIdentity>,
            dagnet_store::store::errors::ControlError,
        >,
    > + Send;
}

/// The host supplies the running version, scheduler mode and its retention policies.
pub trait ServerConfiguration: Clone + Send + Sync + 'static {
    type LocationState: serde::de::DeserializeOwned + serde::Serialize + Send + Sync;
    type RunFailure: serde::de::DeserializeOwned + serde::Serialize + Send + Sync;
    type PersonAccess: serde::Serialize + Send + Sync;
    fn bootstrap(
        self,
        store: &dagnet_store::store::models::ControlStore,
        principal: uuid::Uuid,
        default_role: crate::api::models::DefaultRole,
    ) -> impl Future<
        Output = Result<
            (String, Option<Self::PersonAccess>),
            dagnet_store::store::errors::ControlError,
        >,
    > + Send;
    fn settings(
        self,
        store: &dagnet_store::store::models::ControlStore,
        login_mode: crate::api::models::LoginMode,
        installation: crate::health::models::InstallationRecord,
    ) -> crate::api::models::ServerSettings;
}

/// The host authorizes each read and queues work against its current publication.
pub trait RepublishHost: Send + Sync + 'static {
    fn request_republish(
        store: &dagnet_store::store::models::ControlStore,
        caller: (
            &dagnet_auth::credentials::models::AuditContext,
            Option<uuid::Uuid>,
        ),
        scope: (uuid::Uuid, &str),
        request: &crate::platform::models::PersonWorkRequest,
    ) -> impl Future<Output = Result<bool, dagnet_store::store::errors::ControlError>> + Send;
    fn read_republish(
        store: &dagnet_store::store::models::ControlStore,
        caller: (
            &dagnet_auth::credentials::models::AuditContext,
            Option<uuid::Uuid>,
        ),
        scope: (uuid::Uuid, &str, uuid::Uuid),
        wait: u64,
    ) -> impl Future<
        Output = Result<
            Option<crate::platform::models::RepublishStatus>,
            dagnet_store::store::errors::ControlError,
        >,
    > + Send;
}

pub type PublicationTargets =
    std::sync::Arc<std::collections::BTreeMap<String, crate::api::models::PublicationStore>>;
/// The standalone host's response schemas; each takes the name the shared routes reference.
pub type StandaloneBootstrap =
    crate::api::models::ControlBootstrap<crate::access::models::PersonAccess>;
pub type StandaloneChangeNotice = crate::api::models::ChangeNotice<serde_json::Value>;
pub type StandalonePlatformEvent =
    crate::events::models::PlatformEvent<serde_json::Value, serde_json::Value>;
pub type StandalonePersonPlatformEvent =
    crate::events::models::PersonPlatformEvent<StandalonePlatformEvent>;
pub type StandalonePersonPlatformEventPage =
    crate::events::models::PersonPlatformEventPage<StandalonePersonPlatformEvent>;

/// A host whose runs, checks, published declarations and sensors the person read routes serve.
pub trait PersonApiHost:
    crate::runs::types::RunReadHost
    + crate::node_states::types::CheckHost
    + crate::declarations::types::PublishedReadHost
{
    /// The snapshot document kinds a person who may list a target may read whole; never a per-node document such as a node's source. None unless the host lists them.
    const TARGET_DOCUMENTS: &'static [&'static str] = &[];
}

/// The host-specific parts of project reads, including how a snapshot names its publishing version.
pub trait ProjectReadHost: PersonApiHost + crate::problems::types::ProblemHost {
    type Snapshot: serde::Serialize
        + From<crate::snapshots::models::PublishedSnapshot<Self::Connection>>;
    /// Whether an invalid sensor trial reads as a conflict instead of a bad request.
    const INVALID_TRIAL_IS_CONFLICT: bool;
}

/// An action vocabulary the person read routes authorize with: it names the evidence and sensor reads.
pub trait PersonAction:
    crate::run_output::types::OutputAccess + crate::sensors::types::SensorReadAccess
{
}

/// The extra section a host follows between events and output, and how it labels lost runs.
pub trait RunPageHost: crate::runs::types::RunReadHost {
    type Block: serde::Serialize + From<crate::lost_runs::models::LostRunBlock>;
    type Blocks: serde::Serialize + From<crate::lost_runs::models::LostRunBlocks>;
    type Query: serde::de::DeserializeOwned + Send;
    type Cursor: Send;
    type Section: Send;
    type Page: serde::Serialize;

    fn cursors(query: Self::Query) -> (crate::api::models::StandaloneRunFollowQuery, Self::Cursor);

    /// Authorize and audit the extra read separately. None means the run was not found.
    fn section(
        store: &dagnet_store::store::models::ControlStore,
        person: (&dagnet_auth::credentials::models::AuditContext, uuid::Uuid),
        run: (uuid::Uuid, &str, uuid::Uuid),
        options: (Self::Cursor, crate::api::models::DefaultRole),
    ) -> impl Future<Output = Result<Option<Self::Section>, dagnet_api::api::errors::ApiError>> + Send;

    fn page(
        events: Vec<Self::Event>,
        section: Self::Section,
        output: crate::run_output::models::FollowedOutput,
    ) -> Self::Page;
}
