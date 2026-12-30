//! Authenticate under the same transaction that checks the current grant and admits work.

use crate::credentials::_helpers::secrets::{bearer_id, secret_matches};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use uuid::Uuid;

pub async fn authenticate_worker_session(
    tx: ControlTransaction,
    (location, target): (Uuid, &str),
    (session, bearer): (Uuid, &str),
) -> Result<(ControlTransaction, Option<Uuid>), ControlError> {
    let Some(key) = bearer_id(bearer) else {
        return Ok((tx, None));
    };
    let now = tx.now;
    let (tx, rows) = query(
        tx,
        "SELECT w.principal_id,w.secret_hash FROM {prefix}sandbox_worker_sessions w \
         JOIN {prefix}service_account_keys k ON k.principal_id=w.principal_id \
         JOIN {prefix}principals p ON p.principal_id=w.principal_id \
         JOIN {prefix}service_accounts a ON a.principal_id=w.principal_id \
         WHERE w.session_id=$1 AND w.location_id=$2 AND w.target=$3 AND w.expires_at>$4 \
         AND k.key_id=$5 AND k.revoked_at IS NULL AND (k.expires_at IS NULL OR k.expires_at>$4) \
         AND p.disabled_at IS NULL AND a.publish_location IS NULL AND a.publish_target IS NULL",
        vec![
            Parameter::Id(session),
            Parameter::Id(location),
            Parameter::Text(target.into()),
            Parameter::Time(now),
            Parameter::Id(key),
        ],
    )
    .await?;
    let principal = rows
        .first()
        .filter(|row| {
            row["secret_hash"]
                .as_str()
                .is_some_and(|hash| secret_matches(bearer, hash))
        })
        .map(|row| serde_json::from_value(row["principal_id"].clone()))
        .transpose()
        .map_err(|error| ControlError::Invalid(error.to_string()))?;
    Ok((tx, principal))
}
