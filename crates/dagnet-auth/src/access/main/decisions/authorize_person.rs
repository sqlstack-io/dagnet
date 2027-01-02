//! Check the target using the role resolutions published on default.
use crate::access::models::PermissionScope;
use crate::access::types::{AccessAction, AmbientGrant};
use crate::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;
use uuid::Uuid;
pub async fn authorize_person<A: AccessAction>(
    transaction: ControlTransaction,
    (context, principal_id): (&AuditContext, Uuid),
    scope: &PermissionScope<A>,
    default_role: impl AmbientGrant<A> + Copy,
) -> Result<(ControlTransaction, AuditContext), ControlError> {
    super::authorize_with_resolver::authorize_with_resolver(
        transaction,
        (context, principal_id),
        (scope, None),
        default_role,
    )
    .await
}
