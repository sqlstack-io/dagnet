//! Report the visible targets and actions for the asset server's access page.

use crate::access::main::read_person_access_in::read_person_access_in;
use crate::access::models::{Action, LocationAccess, PersonAccess};
use crate::api::models::DefaultRole;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::{ControlStore, TransactionMode};
use uuid::Uuid;

/// Display only. Never use this summary to authorize a request.
pub async fn read_person_access(
    store: &ControlStore,
    principal_id: Uuid,
    default_role: DefaultRole,
) -> Result<Option<PersonAccess>, ControlError> {
    let transaction = begin(store, TransactionMode::Read).await?;
    let (transaction, grants) =
        read_person_access_in::<Action>(transaction, principal_id, default_role).await?;
    commit(transaction).await?;
    let Some(person) = grants else {
        return Ok(None);
    };
    Ok(Some(PersonAccess {
        principal_id,
        name: person.name,
        actions: person.actions,
        locations: person
            .locations
            .into_iter()
            .map(|current| LocationAccess {
                location_id: current.location_id,
                name: current.name,
                target: current.target,
                actions: current.actions,
            })
            .collect(),
    }))
}
