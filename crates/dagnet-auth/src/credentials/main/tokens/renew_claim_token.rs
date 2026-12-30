//! Slide only the reporting process's live token, never a revoked or expired one.
use crate::credentials::_helpers::secrets::{bearer_id, secret_matches};
use crate::credentials::models::CredentialScope;
use dagnet_store::store::{
    errors::ControlError,
    main::query::query,
    models::{ControlTransaction, Parameter},
};
use uuid::Uuid;

pub async fn renew_claim_token(
    tx: ControlTransaction,
    (session, run, claim): (Uuid, Uuid, Uuid),
    bearer: &str,
) -> Result<(ControlTransaction, bool), ControlError> {
    let Some(id) = bearer_id(bearer) else {
        return Ok((tx, false));
    };
    let now = tx.now;
    let (tx, rows) = query(tx,
        "SELECT t.secret_hash,t.scope_json,s.expires_at FROM {prefix}access_tokens t \
         JOIN {prefix}runs r ON r.run_id=t.run_id JOIN {prefix}sandbox_worker_sessions s ON s.session_id=r.sandbox_worker_session_id \
         WHERE t.token_id=$1 AND t.run_id=$2 AND r.worker_instance=$3 AND s.session_id=$4 \
         AND t.revoked_at IS NULL AND t.expires_at>$5 AND s.expires_at>$5",
        vec![Parameter::Id(id),Parameter::Id(run),Parameter::Id(claim),Parameter::Id(session),Parameter::Time(now)]).await?;
    let Some(row) = rows.first() else {
        return Ok((tx, false));
    };
    if !row["secret_hash"]
        .as_str()
        .is_some_and(|hash| secret_matches(bearer, hash))
        || row["scope_json"]
            != serde_json::json!(CredentialScope::Run {
                run_id: run,
                claim_id: claim
            })
    {
        return Ok((tx, false));
    }
    let (tx, _) = query(tx,"UPDATE {prefix}access_tokens SET expires_at=(SELECT expires_at FROM {prefix}sandbox_worker_sessions WHERE session_id=$2) WHERE token_id=$1",
        vec![Parameter::Id(id),Parameter::Id(session)]).await?;
    Ok((tx, true))
}
