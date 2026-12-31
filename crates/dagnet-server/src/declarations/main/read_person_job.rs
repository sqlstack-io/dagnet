//! One job's declaration needs the same view as the job list: every current node of the target; its values and source need whatever more its host asks.

use uuid::Uuid;

use crate::access::main::authorize_listed_nodes::authorize_listed_nodes;
use crate::api::models::DefaultRole;
use crate::declarations::_helpers::job_detail::job_detail;
use crate::declarations::models::{JobDetailRecord, ServerJobConcurrencyCaps, StoredJob};
use crate::declarations::types::PublishedReadHost;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query_records::query_records;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};

/// The job or group as declared with its groups and job concurrency limits; `None` when the target publishes none by that name, and refusal comes first either way.
pub async fn read_person_job<A, H: PublishedReadHost>(
    store: &ControlStore,
    (context, credentials): (&AuditContext, Uuid),
    (location_id, target, job_key): (Uuid, &str, &str),
    (default_role, caps): (DefaultRole, &ServerJobConcurrencyCaps),
) -> Result<Option<JobDetailRecord<H::ShownWork, H::Variables>>, ControlError>
where
    A: dagnet_auth::access::types::AccessAction + Send + Sync,
    DefaultRole: dagnet_auth::access::types::AmbientGrant<A>,
{
    let (transaction, _, current) = authorize_listed_nodes::<A>(
        begin(store, TransactionMode::Read).await?,
        (context, credentials),
        (location_id, target),
        default_role,
    )
    .await?;
    let (transaction, stored): (_, Vec<StoredJob<H::Work>>) = query_records(
        transaction,
        "SELECT job_key, kind, snapshot_id, definition_json FROM {prefix}jobs \
         WHERE location_id=$1 AND target=$2 ORDER BY job_key",
        vec![Parameter::Id(location_id), Parameter::Text(target.into())],
    )
    .await?;
    let Some(job) = stored.iter().find(|job| job.job_key == job_key) else {
        commit(transaction).await?;
        return Ok(None);
    };
    let (transaction, groups) = H::groups(transaction, job.snapshot_id).await?;
    let (transaction, values) =
        H::may_read_sources(transaction, credentials, (location_id, target, current)).await?;
    let definition = &job.definition_json;
    let (transaction, cursor_type) =
        H::cursor_type(transaction, job.snapshot_id, &definition.selection).await?;
    let (transaction, declarations) = H::declarations(transaction, job.snapshot_id).await?;
    commit(transaction).await?;
    let job_concurrency_caps = caps.on((location_id, target));
    let declaration = values
        .then(|| declarations.jobs.get(job_key).cloned())
        .flatten();
    Ok(Some(job_detail::<H>(
        (job, &stored, &groups),
        (values, cursor_type, declaration),
        &job_concurrency_caps,
    )))
}
