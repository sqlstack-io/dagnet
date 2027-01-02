//! Show the latest compile outcome separately from the version a run will use.
use crate::access::main::authorize_listing::authorize_listing;
use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::snapshots::models::{SnapshotAttempt, SnapshotChoice, SnapshotNames};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_core::redaction::main::redact_text::redact_text;
use dagnet_store::snapshots::models::Target;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{begin::begin, commit::commit, query_records::query_records};
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};
use uuid::Uuid;

pub async fn list_snapshot_names(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    target: &Target,
    default_role: DefaultRole,
) -> Result<SnapshotNames, ControlError> {
    let (tx, _) = authorize_listing::<Action>(
        begin(store, TransactionMode::Read).await?,
        credentials,
        (target.location_id, &target.target),
        default_role,
    )
    .await?;
    let (tx, rows) = query_records::<SnapshotAttempt>(tx,
        "WITH attempts AS (SELECT name, error, snapshot_id, \
            MAX(generation) OVER (PARTITION BY name) AS active, \
            ROW_NUMBER() OVER (PARTITION BY name ORDER BY completed_at DESC, snapshot_id DESC) AS recency \
         FROM {prefix}publications WHERE location_id=$1 AND target=$2 AND retired_at IS NULL AND completed_at IS NOT NULL AND ($3 OR name='default')) \
         SELECT a.name, live.snapshot_id, live.generation, p.source, p.completed_at AS published_at, \
                u.name AS published_by, a.error AS last_error \
         FROM attempts a LEFT JOIN {prefix}publications live ON live.location_id=$1 AND live.target=$2 \
              AND live.name=a.name AND live.generation=a.active \
         JOIN {prefix}publications p ON p.snapshot_id=COALESCE(live.snapshot_id,a.snapshot_id) \
         LEFT JOIN {prefix}principals u ON u.principal_id=p.published_by \
         WHERE a.recency=1 ORDER BY p.completed_at DESC, a.name",
        vec![Parameter::Id(target.location_id), Parameter::Text(target.target.clone()), Parameter::Boolean(target.allow_named_snapshots)],
    ).await?;
    commit(tx).await?;
    Ok(SnapshotNames {
        allow_named_snapshots: target.allow_named_snapshots,
        snapshots: rows
            .into_iter()
            .map(|row| SnapshotChoice {
                name: row.name,
                snapshot_id: row.snapshot_id,
                generation: row.generation,
                branch: row.source.branch,
                commit: row.source.commit,
                dirty: row.source.dirty,
                environment_hash: row.source.env_hash,
                published_at: row.published_at,
                published_by: row.published_by,
                last_error: row.last_error.as_deref().map(redact_text),
            })
            .collect(),
    })
}
