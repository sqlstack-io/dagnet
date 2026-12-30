//! Each section of `server.toml`; a flag given on the command line overrides the file.

use dagnet_cli::server_config::models::{OutputSection, RetentionSection, ServerSection};

use dagnet_server::api::models::OidcAuthentication;
use dagnet_server::api::models::TrustedProxyAuthentication;

use dagnet_server::sandbox_workers::models::SandboxWorkers;

/// Worker-local overrides; never decoded from the published project.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Hardware {
    pub paths: Vec<std::path::PathBuf>,
    pub labels: std::collections::BTreeMap<String, String>,
    pub nvidia: Nvidia,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Nvidia {
    pub sharing: Option<String>,
    pub max_shares_per_gpu: Option<std::num::NonZeroU32>,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerConfig {
    pub host_id: Option<uuid::Uuid>,
    #[serde(default)]
    pub hardware: Hardware,
    #[serde(default)]
    pub server: ServerSection,
    #[serde(default)]
    pub retention: RetentionSection,
    #[serde(default)]
    pub output: OutputSection,
    pub oidc: Option<OidcAuthentication>,
    pub trusted_proxy: Option<TrustedProxyAuthentication>,
    #[serde(default)]
    pub sandbox_workers: SandboxWorkers,
    pub targets:
        Option<std::collections::BTreeMap<String, dagnet_server::api::models::PublicationSettings>>,
}
