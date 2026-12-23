//! The address the development server listens on: loopback, unless `--host` says otherwise.

use std::net::SocketAddr;

use dagnet_cli::server_config::models::ServerSection;
use dagnet_store::store::errors::ControlError;

use crate::argv::models::Namespace;
use crate::server_config::main::control_address::control_address;

/// The address the development server listens on: loopback, unless `--host` says otherwise.
pub fn development_address(namespace: &Namespace) -> Result<SocketAddr, ControlError> {
    control_address(namespace, false, &ServerSection::default())?
        .ok_or_else(|| ControlError::Invalid("development address is required".into()))
}
