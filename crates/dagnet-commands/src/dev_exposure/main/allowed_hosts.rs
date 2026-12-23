//! The `--allow-host` names in lower case, IPv6 addresses in brackets.

use dagnet_store::store::errors::ControlError;

use crate::argv::main::texts::texts;
use crate::argv::models::Namespace;
use crate::dev_exposure::_helpers::allowed_host::allowed_host;

/// The `--allow-host` names in lower case, IPv6 addresses in brackets.
pub fn allowed_hosts(namespace: &Namespace) -> Result<Vec<String>, ControlError> {
    texts(namespace, "development_allow_host")
        .unwrap_or_default()
        .iter()
        .map(|value| allowed_host(value))
        .collect()
}
