//! Keep standalone checkout settings out of hosts without publication support.
use crate::argv::models::Namespace;
use crate::server_config::main::read_publication_config::read_publication_config;
use crate::server_config::models::ServerConfig;
use dagnet_store::store::errors::ControlError;

pub fn read_server_config(namespace: &Namespace) -> Result<ServerConfig, ControlError> {
    let config = read_publication_config(namespace)?;
    if config.targets.is_some() {
        return Err(ControlError::Invalid(
            "Unknown server configuration section: targets".into(),
        ));
    }
    Ok(config)
}
