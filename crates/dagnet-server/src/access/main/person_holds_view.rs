//! Whether a person may view every node of a target, unaudited: a change feed rechecks it before every notice.

use uuid::Uuid;

use crate::access::main::holds_target_in::holds_target_in;
use crate::access::models::Action;
use crate::api::models::DefaultRole;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::{ControlStore, TransactionMode};

/// False for a disabled or unknown person and for a target with no current publication at a location that isn't archived.
pub async fn person_holds_view(
    store: &ControlStore,
    principal_id: Uuid,
    (location_id, target): (Uuid, &str),
    default_role: DefaultRole,
) -> Result<bool, ControlError> {
    let (transaction, holds) = holds_target_in(
        begin(store, TransactionMode::Read).await?,
        principal_id,
        (Action::View, location_id, target),
        default_role,
    )
    .await?;
    commit(transaction).await?;
    Ok(holds)
}
