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
    pub(crate) keyed: bool,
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
