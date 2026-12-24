//! A person who may view a target reads past runs' results for the run selectors of a command they run elsewhere.

use std::collections::BTreeSet;

use uuid::Uuid;

use crate::access::main::listing_read::listing_read;
use crate::api::models::DefaultRole;
use crate::runs::models::PastRunsRead;
use crate::runs::types::SelectionHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// The runs `ids` name in the location and target, each by the ID as given, or why one can't be read.
pub async fn read_person_past_runs<A: AccessAction + Send + Sync, H: SelectionHost>(
    store: &ControlStore,
    (host, credentials): (&H, (&AuditContext, Uuid)),
    (scope, ids): ((Uuid, &str), &BTreeSet<String>),
    default_role: DefaultRole,
) -> Result<PastRunsRead<H::PastRun>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let past = listing_read::<A, _, _>(
        store,
        (credentials, default_role),
        scope,
        |transaction, _| host.past_runs(transaction, scope, ids),
    )
    .await?;
    Ok(match past {
        Ok(runs) => PastRunsRead { runs, error: None },
        Err(error) => PastRunsRead {
            runs: Default::default(),
            error: Some(error),
        },
    })
}
