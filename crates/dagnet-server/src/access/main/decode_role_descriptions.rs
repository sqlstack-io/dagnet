//! What each custom role is for, as its published `roles` document describes it.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::access::_helpers::custom_roles::role_definitions;
use dagnet_auth::access::types::AccessAction;
use dagnet_store::store::errors::ControlError;

/// Each custom role's description, by key, from a `roles` document.
pub fn decode_role_descriptions<A: AccessAction>(
    document: Option<&Value>,
) -> Result<BTreeMap<String, String>, ControlError> {
    Ok(role_definitions::<A>(document)?
        .into_iter()
        .map(|(key, role)| (key, role.description))
        .collect())
}
