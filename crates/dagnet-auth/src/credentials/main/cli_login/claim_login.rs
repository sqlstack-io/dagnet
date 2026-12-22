//! Exchange an approval with the default HTTPS idle timeout.
use crate::credentials::main::cli_login::claim_with_idle::claim_with_idle;
use crate::credentials::models::{AuditContext, ClaimedLogin};
use dagnet_store::store::{errors::ControlError, models::ControlStore};
use uuid::Uuid;

pub async fn claim_login(
    store: &ControlStore,
    context: &AuditContext,
    (id, client_secret): (Uuid, &str),
) -> Result<ClaimedLogin, ControlError> {
    claim_with_idle(
        store,
        context,
        (id, client_secret),
        crate::credentials::constants::CLI_IDLE_MINUTES,
    )
    .await
}
