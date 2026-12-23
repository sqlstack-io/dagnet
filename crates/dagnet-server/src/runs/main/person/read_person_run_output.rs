//! Run output and error text can quote data, so they need view.evidence on every node the run selected.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::evidence::constants::REPEATED_READ_AUDIT;
use crate::evidence::main::sensitive_run_read::sensitive_run_read;
use crate::runs::types::RunReadHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// `None` when the run is not in this location and target; each read is authorized for `evidence` and audited like check evidence.
pub async fn read_person_run_output<A: AccessAction + Send + Sync, H: RunReadHost>(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    (run, evidence): ((Uuid, &str, Uuid), A),
    default_role: DefaultRole,
) -> Result<Option<H::Output>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    sensitive_run_read(
        store,
        credentials,
        (run, default_role, evidence),
        (
            (
                "output.read",
                async |transaction, scope| H::run_output(transaction, scope).await,
                H::output_summary,
            ),
            Some(REPEATED_READ_AUDIT),
        ),
    )
    .await
}
