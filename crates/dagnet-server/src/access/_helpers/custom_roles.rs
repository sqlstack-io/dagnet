//! Published project roles take effect at once; their node coverage follows each snapshot.

use std::collections::BTreeMap;

use dagnet_auth::access::models::RoleGrant;
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use serde::Serialize;
use serde_json::Value;

use crate::access::models::RoleDefinition;
use crate::access::types::AuditAccess;
use dagnet_auth::access::types::AccessAction;
use dagnet_store::store::errors::ControlError;

pub(crate) const BUILTIN: [&str; 4] = ["viewer", "operator", "developer", "admin"];

/// A grant names nodes and permissions, and none of the administrative ones a custom role may not hold.
pub(crate) fn valid_grant<A: AuditAccess>(grant: &RoleGrant<A>) -> bool {
    let administrative = [A::USER_MANAGE, A::ROLE_ASSIGN, A::audit_view()];
    let blank_selector = grant
        .nodes
        .iter()
        .any(|selector| selector.trim().is_empty());
    let holds_administrative = grant
        .permissions
        .iter()
        .any(|action| administrative.contains(action));
    !grant.nodes.is_empty()
        && !blank_selector
        && !grant.permissions.is_empty()
        && !holds_administrative
}

/// A `roles` document's definitions by key; none without the document.
pub(crate) fn role_definitions<A: AccessAction>(
    document: Option<&Value>,
) -> Result<BTreeMap<String, RoleDefinition<A>>, ControlError> {
    document.map_or_else(
        || Ok(BTreeMap::new()),
        |document| {
            serde_json::from_value(document.clone())
                .map_err(|error| ControlError::Invalid(format!("roles: {error}")))
        },
    )
}

pub(crate) fn grants_digest<A: Serialize>(
    grants: Option<&[RoleGrant<A>]>,
) -> Result<Option<String>, ControlError> {
    let Some(grants) = grants else {
        return Ok(None);
    };
    let text =
        serde_json::to_string(grants).map_err(|error| ControlError::Invalid(error.to_string()))?;
    Ok(Some(sha256_hex(text.as_bytes())))
}
