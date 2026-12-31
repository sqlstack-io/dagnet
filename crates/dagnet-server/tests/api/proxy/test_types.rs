use crate::actions::Action;
use crate::store_test_types::Backend;
use dagnet_auth::access::{
    models::BuiltinRole,
    types::{AccessAction, AmbientGrant},
};
use dagnet_server::api::models::DefaultRole;

/// A host with its own check-in format requires an explicit health payload.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub(crate) struct HostReport {
    health: dagnet_server::scheduler::models::AssetHealth,
    target: String,
    session_id: uuid::Uuid,
}

impl dagnet_server::location_health::types::LocationReport for HostReport {
    type DeployExtra = ();
    const UNSTATED_KINDS: &'static [&'static str] = &[];
    fn target(&self) -> &str {
        &self.target
    }
    fn session_id(&self) -> uuid::Uuid {
        self.session_id
    }
    fn phase(&self) -> dagnet_server::location_health::models::ReportPhase {
        dagnet_server::location_health::models::ReportPhase::CheckIn
    }
    fn failed_deploy(
        &self,
        _: chrono::DateTime<chrono::Utc>,
    ) -> Option<dagnet_server::location_health::models::FailedDeploy<()>> {
        None
    }
    fn job_concurrency_limit_capped(
        snapshot: &dagnet_server::platform::models::SnapshotRecord,
        jobs: Vec<dagnet_server::location_health::models::JobConcurrencyCapWarning>,
    ) -> Self {
        Self {
            target: snapshot.target.clone(),
            session_id: uuid::Uuid::nil(),
            health: dagnet_server::scheduler::models::AssetHealth::JobConcurrencyLimitCapped {
                generation: snapshot.generation,
                jobs,
            },
        }
    }
}

pub(crate) struct LeaseReadTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_amount: i64,
}
pub(crate) struct HttpLoginTestCase {
    pub(crate) description: &'static str,
    pub(crate) enabled: bool,
    pub(crate) expected_status: reqwest::StatusCode,
}

impl AmbientGrant<Action> for DefaultRole {
    fn ambient_grant(&self, action: Action) -> Option<String> {
        (*self == DefaultRole::Viewer && Action::builtin_allows(BuiltinRole::Viewer, action))
            .then(|| "default:viewer".into())
    }
}
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct RunRequest {
    pub(crate) location_id: uuid::Uuid,
    pub(crate) target: String,
}
pub(crate) struct ProxyPeerTrustTestCase {
    pub(crate) description: &'static str,
    pub(crate) login: dagnet_server::api::models::HumanLogin,
    pub(crate) peer: &'static str,
    pub(crate) forwarding_headers: &'static [(&'static str, &'static str)],
    pub(crate) username: &'static str,
    pub(crate) expected_status: reqwest::StatusCode,
    pub(crate) expected_provisioned: bool,
}

/// One request from a trusted proxy peer, naming a person, under one `Host` and set of headers.
pub(crate) struct ProxyHostTestCase {
    pub(crate) description: &'static str,
    pub(crate) allowed_hosts: &'static [&'static str],
    pub(crate) peer: &'static str,
    pub(crate) request: (&'static str, &'static str),
    pub(crate) headers: &'static [(&'static str, &'static str)],
    pub(crate) username: &'static str,
    pub(crate) expected_status: reqwest::StatusCode,
    pub(crate) expected_provisioned: bool,
}

pub(crate) struct ProxyPeersDefaultTestCase {
    pub(crate) description: &'static str,
    pub(crate) configuration: serde_json::Value,
    pub(crate) expected_peers: &'static [&'static str],
}
pub(crate) struct ProxyBindingTestCase {
    pub(crate) description: &'static str,
    pub(crate) expected_status: reqwest::StatusCode,
}
pub(crate) struct LoginModeTestCase {
    pub(crate) description: &'static str,
    pub(crate) login: fn() -> dagnet_server::api::models::HumanLogin,
    pub(crate) expected_status: reqwest::StatusCode,
    pub(crate) expected_mode: &'static str,
}
pub(crate) struct ProxyKeyTestCase {
    pub(crate) description: &'static str,
    /// The proxy's only trusted peer; the test client is `127.0.0.1`.
    pub(crate) trusted_peer: &'static str,
    pub(crate) keyed: bool,
    pub(crate) expected_status: reqwest::StatusCode,
    /// Whom the request authenticated as; empty when it was refused.
    pub(crate) expected_identity: fn(uuid::Uuid, uuid::Uuid) -> Option<uuid::Uuid>,
}
pub(crate) struct KeyOnlyTestCase {
    pub(crate) description: &'static str,
    pub(crate) scheme: Option<&'static str>,
    pub(crate) expected_status: reqwest::StatusCode,
    pub(crate) expected_cache_control: &'static str,
}
pub(crate) struct PasswordPersonTestCase {
    pub(crate) description: &'static str,
    /// Whose session asks, signed in with the shared password; none asks signed out.
    pub(crate) signed_in_as: &'static [&'static str],
    pub(crate) body: serde_json::Value,
    pub(crate) expected_status: reqwest::StatusCode,
    /// Whether the new person can then sign in with the password given.
    pub(crate) expected_sign_in: bool,
    /// The built-in roles the new person holds everywhere afterwards.
    pub(crate) expected_roles: &'static [&'static str],
}

/// A way people sign in other than passwords, built for the development person.
pub(crate) struct NoPasswordPeopleTestCase {
    pub(crate) description: &'static str,
    pub(crate) login: fn(uuid::Uuid) -> dagnet_server::api::models::HumanLogin,
    pub(crate) expected_status: reqwest::StatusCode,
}

pub(crate) struct TestApi {
    pub(crate) url: String,
    pub(crate) shutdown: tokio::sync::oneshot::Sender<()>,
    pub(crate) task: tokio::task::JoinHandle<std::io::Result<()>>,
}
pub(crate) struct ExternalSessionTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_viewer_statuses: [u16; 3],
}
pub(crate) struct PasswordApiTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_lifetime: i64,
}
pub(crate) struct ProxyApiTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) trusted_peer: &'static str,
    pub(crate) expected_sessions: i64,
}

#[derive(Clone)]
pub(crate) struct Host;
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Work {
    pub(crate) request_json: RunRequest,
    pub(crate) expires_at: chrono::DateTime<chrono::Utc>,
}
pub(crate) struct ReleaseHandshakeTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    /// The `x-sqlbuild-version` both send; none for a release older than the header.
    pub(crate) sent: Option<&'static str>,
    /// The location's poll status, its refusal code and reason, and whether it claimed the work.
    pub(crate) expected_poll: (u16, Option<&'static str>, Option<&'static str>, bool),
    /// The run process's execution read status.
    pub(crate) expected_run_process_status: u16,
    /// Whether the audit names the refusal, which a second refusal within a minute, after another check-in, doesn't record again.
    pub(crate) expected_refusal_recorded: bool,
}

pub(crate) struct AssetGroupTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    /// Each publication's generation: three refused groups, then the valid one.
    pub(crate) expected_published: [serde_json::Value; 4],
    pub(crate) expected_group_status: &'static str,
}
pub(crate) struct PublicationTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_generation: i64,
}
pub(crate) struct OidcApiTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_authentications: usize,
}

pub(crate) struct OidcGroupsTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_granting_role: &'static str,
    pub(crate) expected_rejected_mappings: usize,
}

pub(crate) struct OidcThrottleTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_allowed: usize,
}

pub(crate) struct AnonymousTestCase {
    pub(crate) description: &'static str,
    pub(crate) allowed: bool,
    pub(crate) evidence: bool,
    pub(crate) expected_default: reqwest::StatusCode,
    pub(crate) expected_output: reqwest::StatusCode,
}
/// A large republish under request load, and the bounds it must stay in.
pub(crate) struct RepublishLoadTestCase {
    pub(crate) description: &'static str,
    pub(crate) nodes: usize,
    /// Catalogs, node-list bodies and states bodies the republish built, however many people read.
    pub(crate) expected_bodies: [usize; 3],
    pub(crate) expected_slowest_livez_ms_at_most: u64,
    pub(crate) expected_idle_samples_at_most: usize,
}
/// What one republish under load measured.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct RepublishLoad {
    pub(crate) caught_up: bool,
    pub(crate) livez_answers: usize,
    pub(crate) slowest_livez_ms: u64,
    pub(crate) bodies: [usize; 3],
    /// The most samples, `SAMPLE_EVERY` apart, that saw one session idle in a transaction between the same two statements.
    pub(crate) idle_samples: usize,
    pub(crate) longest_idle_in_transaction_ms: u64,
}

pub(crate) struct DeclarationSourcesTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    /// The generation each publication gets: one naming an unknown job, then the valid one.
    pub(crate) expected_published: [serde_json::Value; 2],
    pub(crate) expected_job_line: u32,
    pub(crate) expected_schedule_line: u32,
}

pub(crate) struct LiveReportTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    /// The run's step and node events, in order, however often its report was read.
    pub(crate) expected_events: [&'static str; 6],
    /// Why a run whose report names a node outside its selection fails.
    pub(crate) expected_broken_reason: &'static str,
}

/// A location with a person, a publication route and a publisher's token, which publishes the jobs `graph` declares.
pub(crate) struct Published {
    pub(crate) location_id: uuid::Uuid,
    pub(crate) context: dagnet_auth::credentials::models::AuditContext,
    pub(crate) administrator: uuid::Uuid,
    pub(crate) routes: axum::Router,
    pub(crate) bearer: String,
    pub(crate) grant: dagnet_server::api::models::PublicationGrant,
}

pub(crate) struct DefinitionChangeTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    /// Whether each node reads as built from another definition after the republish, by key.
    pub(crate) expected_changed: [(&'static str, bool); 2],
}
