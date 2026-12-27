//! Whether a person holds an action on every node of a target, unaudited: change notices recheck view before every notice, and reads trim detail with it.

use uuid::Uuid;

use crate::access::main::holds_target_in::holds_target_in;
use crate::api::models::DefaultRole;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::{ControlStore, TransactionMode};

/// Whether an active person holds `action` on every current node of the target; with view, as listings require.
pub async fn person_holds_target<A: AccessAction>(
    store: &ControlStore,
    principal_id: Uuid,
    scope: (A, Uuid, &str),
    default_role: DefaultRole,
) -> Result<bool, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let transaction = begin(store, TransactionMode::Read).await?;
    let (transaction, holds) =
        holds_target_in::<A>(transaction, principal_id, scope, default_role).await?;
    commit(transaction).await?;
    Ok(holds)
}
