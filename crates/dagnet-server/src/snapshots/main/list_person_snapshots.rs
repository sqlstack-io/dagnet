//! A person browses a target's publications only with view on every current node, like its jobs.

use uuid::Uuid;

use crate::access::main::authorize_listing::authorize_listing;
use crate::api::models::DefaultRole;
use crate::declarations::types::PublishedReadHost;
use crate::snapshots::_helpers::change_details::changed_definitions;
use crate::snapshots::_helpers::published_listing::{published_changes, published_snapshots};
use crate::snapshots::models::PublishedSnapshot;
use dagnet_auth::access::main::administrators::person_assigns_roles::person_assigns_roles;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};

/// Newest first, at most 100 publications, with what changed in each changed node; changed roles are named only for people who assign roles.
pub async fn list_person_snapshots<A, H: PublishedReadHost>(
    store: &ControlStore,
    (context, credentials): (&AuditContext, Uuid),
    ((location_id, target), limit): ((Uuid, &str), u32),
    default_role: DefaultRole,
) -> Result<Vec<PublishedSnapshot<H::Connection>>, ControlError>
where
    A: dagnet_auth::access::types::AccessAction + Send + Sync,
    DefaultRole: dagnet_auth::access::types::AmbientGrant<A>,
{
    let (transaction, _) = authorize_listing::<A>(
        begin(store, TransactionMode::Read).await?,
        (context, credentials),
        (location_id, target),
        default_role,
    )
    .await?;
    let scope = vec![
        Parameter::Id(location_id),
        Parameter::Text(target.into()),
        Parameter::Integer(i64::from(limit.min(100))),
    ];
    let (transaction, published) = query(transaction,
        "SELECT snapshot_id, generation, git_revision, CASE WHEN git_dirty THEN 1 ELSE 0 END AS git_dirty, git_author, environment_hash, {prefix}version AS version, published_at \
         FROM {prefix}snapshots WHERE location_id=$1 AND target=$2 ORDER BY generation DESC LIMIT $3",
        scope.clone()).await?;
    let (transaction, changed) = query(transaction,
        "SELECT c.snapshot_id, c.change_kind, c.subject_key, c.before_hash, c.after_hash FROM {prefix}snapshot_changes c \
         WHERE c.snapshot_id IN (SELECT s.snapshot_id FROM {prefix}snapshots s WHERE s.location_id=$1 AND s.target=$2 \
           ORDER BY s.generation DESC LIMIT $3) ORDER BY c.snapshot_id, c.change_seq",
        scope.clone()).await?;
    let (transaction, definitions) = changed_definitions(transaction, scope.clone()).await?;
    let (transaction, connections) = H::connections(transaction, scope).await?;
    let (transaction, names_roles) = person_assigns_roles::<A>(transaction, credentials).await?;
    commit(transaction).await?;
    published_snapshots(
        published,
        published_changes(changed, (names_roles, &definitions))?,
        connections,
    )
}
