//! A run credential must commit with the remote claim it authorizes.
use crate::credentials::_helpers::tokens::issue;
use crate::credentials::models::{AuditContext, CredentialScope, IssuedToken};
use dagnet_store::store::{errors::ControlError, models::ControlTransaction};
use uuid::Uuid;

pub async fn issue_claim_token(
    tx: ControlTransaction,
    context: &AuditContext,
    (run_id, claim_id): (Uuid, Uuid),
    expires_at: chrono::DateTime<chrono::Utc>,
) -> Result<(ControlTransaction, IssuedToken), ControlError> {
    issue(
        tx,
        context,
        CredentialScope::Run { run_id, claim_id },
        expires_at,
    )
    .await
}
