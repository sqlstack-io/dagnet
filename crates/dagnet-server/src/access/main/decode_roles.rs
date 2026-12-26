//! A published `roles` document's custom roles, refused unless every role is one a project may define.

use std::collections::BTreeMap;

use dagnet_auth::access::models::RoleGrant;
use serde_json::Value;

use crate::access::_helpers::custom_roles::{BUILTIN, role_definitions, valid_grant};
use crate::access::types::AuditAccess;
use dagnet_store::store::errors::ControlError;

/// Each custom role's grants, sorted and without repeats; refused unless each role is one a project may define.
pub fn decode_roles<A: AuditAccess>(
    document: Option<&Value>,
) -> Result<BTreeMap<String, Vec<RoleGrant<A>>>, ControlError> {
    let mut published: BTreeMap<String, Vec<RoleGrant<A>>> = BTreeMap::new();
    for (key, definition) in role_definitions::<A>(document)? {
        if key.trim().is_empty()
            || BUILTIN.contains(&key.to_lowercase().as_str())
            || definition.description.trim().is_empty()
            || definition.grants.is_empty()
            || !definition.grants.iter().all(valid_grant)
        {
            return Err(ControlError::Invalid(format!(
                "role {key} needs a description, a key that is not a built-in role, and grants of node selectors with only non-administrative permissions"
            )));
        }
        let mut grants = definition.grants;
        grants.sort();
        grants.dedup();
        published.insert(key, grants);
    }
    Ok(published)
}
