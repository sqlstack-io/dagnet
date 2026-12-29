//! The standalone server's served checkout and recent publications for one location target.
use crate::access::main::authorize_listing::authorize_listing;
use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::snapshots::models::{PublicationQuery, PublicationSummary};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};
use dagnet_store::store::types::Row;
use uuid::Uuid;

/// With no page, rank all names before loading the metadata of their three newest versions.
pub(crate) async fn publication_rows(
    store: &ControlStore,
    person: (&AuditContext, Uuid),
    ((location_id, target), page): ((Uuid, &str), Option<PublicationQuery>),
    default_role: DefaultRole,
) -> Result<Vec<Row>, ControlError> {
    let (transaction, _) = authorize_listing::<Action>(
        begin(store, TransactionMode::Read).await?,
        person,
        (location_id, target),
        default_role,
    )
    .await?;
    let mut args = vec![Parameter::Id(location_id), Parameter::Text(target.into())];
    let (source, extra, order) = if let Some(options) = page {
        args.push(Parameter::Integer(i64::from(
            options.limit.unwrap_or(20).min(100),
        )));
        if options.name.is_none() && options.before_generation.is_none() {
            (
                "SELECT snapshot_id FROM (SELECT snapshot_id FROM {prefix}snapshots WHERE location_id=$1 AND target=$2 ORDER BY generation DESC LIMIT $3) recent UNION SELECT snapshot_id FROM served",
                "",
                "serving DESC, s.generation DESC LIMIT $3",
            )
        } else {
            args.push(Parameter::OptionalText(options.name));
            args.push(Parameter::Integer(
                options.before_generation.unwrap_or(i64::MAX),
            ));
            (
                "SELECT s.snapshot_id FROM {prefix}snapshots s LEFT JOIN {prefix}publications p ON p.snapshot_id=s.snapshot_id \
              WHERE s.location_id=$1 AND s.target=$2 AND (CAST($4 AS TEXT) IS NULL OR COALESCE(p.name,'default')=$4) AND s.generation<$5 \
              ORDER BY s.generation DESC LIMIT $3",
                "s.generation AS target_generation,",
                "s.generation DESC",
            )
        }
    } else {
        (
            "SELECT * FROM (SELECT s.snapshot_id, COALESCE(p.name,'default') AS group_name, \
          COUNT(*) OVER (PARTITION BY COALESCE(p.name,'default')) AS retained, \
          MAX(CASE WHEN c.snapshot_id IS NOT NULL THEN COALESCE(p.generation,s.generation) END) OVER (PARTITION BY COALESCE(p.name,'default')) AS serving_generation, \
          ROW_NUMBER() OVER (PARTITION BY COALESCE(p.name,'default') ORDER BY s.generation DESC) AS recency \
          FROM {prefix}snapshots s LEFT JOIN {prefix}publications p ON p.snapshot_id=s.snapshot_id LEFT JOIN served c ON c.snapshot_id=s.snapshot_id \
          WHERE s.location_id=$1 AND s.target=$2) ranked WHERE recency<=3",
            "s.generation AS target_generation, ids.group_name, ids.retained, ids.serving_generation,",
            "CASE WHEN ids.group_name='default' THEN 0 ELSE 1 END, ids.group_name, s.generation DESC",
        )
    };
    let (transaction, rows) = query(transaction,
        &format!("WITH served AS (SELECT snapshot_id FROM {{prefix}}current_snapshots WHERE location_id=$1 AND target=$2), ids AS ({source}) \
         SELECT {extra} s.snapshot_id, COALESCE(p.generation,s.generation) AS generation, p.name AS snapshot_name, p.source, \
         CASE WHEN c.snapshot_id IS NULL THEN 0 ELSE 1 END AS serving, s.git_revision, CASE WHEN s.git_dirty THEN 1 ELSE 0 END AS git_dirty, \
         s.git_author, s.{{prefix}}version AS version, s.published_at, u.name AS published_by \
         FROM ids JOIN {{prefix}}snapshots s ON s.snapshot_id=ids.snapshot_id \
         LEFT JOIN served c ON c.snapshot_id=s.snapshot_id LEFT JOIN {{prefix}}publications p ON p.snapshot_id=s.snapshot_id \
         LEFT JOIN {{prefix}}principals u ON u.principal_id=p.published_by ORDER BY {order}"), args,
    ).await?;
    commit(transaction).await?;
    Ok(rows)
}

pub(crate) fn summary(mut row: Row) -> Result<PublicationSummary, ControlError> {
    for key in ["serving", "git_dirty"] {
        row.insert(key.into(), (row[key].as_i64() == Some(1)).into());
    }
    let bytes = row["source"]["size"].as_i64();
    row.insert("upload_bytes".into(), bytes.into());
    decode_row(row)
}
