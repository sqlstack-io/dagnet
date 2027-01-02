//! Check the target using the role resolutions published on default.
use crate::access::models::{GrantDecision, PermissionScope};
use crate::access::types::{AccessAction, AmbientGrant};
use dagnet_store::store::types::Row;
pub fn decide_grant<A: AccessAction>(
    rows: &[Row],
    scope: &PermissionScope<A>,
    default_role: impl AmbientGrant<A>,
) -> GrantDecision {
    super::decide_with_resolver::decide_with_resolver(rows, scope, default_role, None)
}
