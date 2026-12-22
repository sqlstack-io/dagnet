//! A service account is a principal with one built-in role or one publication scope and a key that is returned only once.

use serde_json::json;

use crate::access::_helpers::adder_scopes::required_scopes;
use crate::access::_helpers::role_assignments::assign_role_in;
use crate::access::_helpers::service_accounts::{
    add_service_principal, audit_change, begin_change, check_name, read_service_account,
};
use crate::access::models::{Grant, IssuedServiceKey, ServiceAccountAuthority};
use crate::access::models::{RoleAssignmentRequest, RoleKey};
use crate::access::types::AccessAction;
use crate::credentials::main::service_keys::issue_service_key::issue_service_key;
use crate::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

pub(crate) async fn create<A: AccessAction>(
    store: &ControlStore,
    (context, authority): (&AuditContext, ServiceAccountAuthority),
    (name, description, chosen_key): (&str, Option<&str>, Option<&str>),
    (key_prefix, grant): (&str, Grant<'_>),
) -> Result<IssuedServiceKey, ControlError> {
    let name = name.trim();
    check_name(name)?;
    if chosen_key.is_some() && matches!(authority, ServiceAccountAuthority::Person(_)) {
        return Err(ControlError::Invalid(
            "a chosen key can only be imported with the CLI".into(),
        ));
    }
    let (role, publisher, audit_role) = match grant {
        Grant::Builtin(role) => (Some(role), None, json!(role)),
        Grant::Publisher(location, target) => (
            None,
            Some((location, target)),
            json!({"snapshot.publish":{"location_id":location,"target":target}}),
        ),
    };
    let scopes = required_scopes::<A>(role);
    let (transaction, authorized) = begin_change(store, (context, authority), &scopes).await?;
    let (transaction, principal_id) =
        add_service_principal(transaction, &authorized, (name, description), publisher).await?;
    let (transaction, issued) = issue_service_key(
        transaction,
        &authorized,
        (principal_id, chosen_key, key_prefix),
    )
    .await?;
    let transaction = audit_change(
        transaction,
        &authorized,
        (principal_id, "service_account.created"),
        (
            json!(null),
            json!({"name": name, "role": audit_role, "key_prefix": issued.prefix,
                   "key_origin": issued.origin}),
        ),
    )
    .await?;
    let Some(builtin) = role else {
        return Ok(IssuedServiceKey {
            account: crate::access::_helpers::service_accounts::finish_change(
                transaction,
                principal_id,
            )
            .await?,
            key: issued.key,
        });
    };
    let role = RoleAssignmentRequest {
        principal_id,
        role: RoleKey::Builtin(builtin),
        location_id: None,
        target: None,
        revoke: false,
    };
    assign_role_in(transaction, &authorized, &role).await?;
    Ok(IssuedServiceKey {
        account: read_service_account(store, principal_id).await?,
        key: issued.key,
    })
}
