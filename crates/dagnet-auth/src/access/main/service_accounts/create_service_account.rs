use crate::access::_helpers::create_account::create;
use crate::access::models::NewServiceAccount;
use crate::access::models::{Grant, IssuedServiceKey, ServiceAccountAuthority};
use crate::access::types::AccessAction;
use crate::credentials::models::AuditContext;
use dagnet_store::store::{errors::ControlError, models::ControlStore};
/// Adds `request`'s account with a new key or the owner's `chosen_key`; a person needs `user.manage` and `role.assign`.
pub async fn create_service_account<A: AccessAction>(
    store: &ControlStore,
    (context, authority): (&AuditContext, ServiceAccountAuthority),
    (request, chosen_key): (&NewServiceAccount, Option<&str>),
    key_prefix: &str,
) -> Result<IssuedServiceKey, ControlError> {
    create::<A>(
        store,
        (context, authority),
        (&request.name, request.description.as_deref(), chosen_key),
        (key_prefix, Grant::Builtin(request.role)),
    )
    .await
}
