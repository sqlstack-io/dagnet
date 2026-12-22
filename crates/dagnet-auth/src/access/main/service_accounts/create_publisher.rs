use crate::access::_helpers::create_account::create;
use crate::access::models::{Grant, IssuedServiceKey, ServiceAccountAuthority};
use crate::access::types::AccessAction;
use crate::credentials::models::AuditContext;
use dagnet_store::store::{errors::ControlError, models::ControlStore};
/// The store owner can issue a key for default publication on one location and target.
pub async fn create_publisher<A: AccessAction>(
    store: &ControlStore,
    context: &AuditContext,
    account: (&str, Option<&str>, Option<&str>),
    (prefix, location, target): (&str, uuid::Uuid, &str),
) -> Result<IssuedServiceKey, ControlError> {
    if target.trim().is_empty() {
        return Err(ControlError::Invalid("publisher needs a target".into()));
    }
    create::<A>(
        store,
        (context, ServiceAccountAuthority::Owner),
        account,
        (prefix, Grant::Publisher(location, target)),
    )
    .await
}
