//! The standalone server's served checkout and recent publications for one location target.
use crate::access::main::authorize_listing::authorize_listing;
use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::snapshots::models::PublicationSummary;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};
use uuid::Uuid;

/// Reserve the first row for the served snapshot even after many named uploads.
pub async fn list_person_publications(
    store: &ControlStore,
    person: (&AuditContext, Uuid),
    ((location_id, target), limit): ((Uuid, &str), u32),
    default_role: DefaultRole,
) -> Result<Vec<PublicationSummary>, ControlError> {
    let (transaction, _) = authorize_listing::<Action>(
        begin(store, TransactionMode::Read).await?,
        person,
        (location_id, target),
        default_role,
    )
    .await?;
    let (transaction, rows) = query(transaction,
        "WITH recent AS (SELECT snapshot_id FROM {prefix}snapshots WHERE location_id=$1 AND target=$2 ORDER BY generation DESC LIMIT $3), \
         served AS (SELECT snapshot_id FROM {prefix}current_snapshots WHERE location_id=$1 AND target=$2) \
         SELECT s.snapshot_id, COALESCE(p.generation,s.generation) AS generation, p.name AS snapshot_name, p.source, \
         CASE WHEN c.snapshot_id IS NULL THEN 0 ELSE 1 END AS serving, s.git_revision, CASE WHEN s.git_dirty THEN 1 ELSE 0 END AS git_dirty, \
         s.git_author, s.{prefix}version AS version, s.published_at, u.name AS published_by \
         FROM (SELECT snapshot_id FROM recent UNION SELECT snapshot_id FROM served) ids \
         JOIN {prefix}snapshots s ON s.snapshot_id=ids.snapshot_id \
         LEFT JOIN served c ON c.snapshot_id=s.snapshot_id LEFT JOIN {prefix}publications p ON p.snapshot_id=s.snapshot_id \
         LEFT JOIN {prefix}principals u ON u.principal_id=p.published_by \
         ORDER BY serving DESC, s.generation DESC LIMIT $3",
        vec![Parameter::Id(location_id), Parameter::Text(target.into()), Parameter::Integer(i64::from(limit.min(100)))],
    ).await?;
    commit(transaction).await?;
    rows.into_iter()
        .map(|mut row| {
            for key in ["serving", "git_dirty"] {
                row.insert(key.into(), (row[key].as_i64() == Some(1)).into());
            }
            let bytes = row["source"]["size"].as_i64();
            row.insert("upload_bytes".into(), bytes.into());
            decode_row(row)
        })
        .collect()
}
