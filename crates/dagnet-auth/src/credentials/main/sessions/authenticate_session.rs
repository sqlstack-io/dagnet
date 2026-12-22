//! Live person eligibility, password versions and revocation apply to every browser request.

use crate::credentials::_helpers::active_session::active_session;
use crate::credentials::_helpers::secrets::{bearer_id, secret_matches};
use crate::credentials::models::{SessionAccess, SessionIdentity};
use chrono::{Duration, SubsecRound};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};

/// CLI sessions recheck expiry and authority after waiting for the writer lock.
pub async fn authenticate_session(
    store: &ControlStore,
    bearer: &str,
    access: SessionAccess<'_>,
) -> Result<Option<SessionIdentity>, ControlError> {
    let Some(id) = bearer_id(bearer) else {
        return Ok(None);
    };
    let (transaction, session) =
        active_session(begin(store, TransactionMode::Read).await?, id).await?;
    commit(transaction).await?;
    let Some(session) = session else {
        return Ok(None);
    };
    let csrf_matches = match access {
        SessionAccess::Read => true,
        SessionAccess::Write { csrf } => secret_matches(csrf, &session.csrf_hash),
    };
    if !secret_matches(bearer, &session.secret_hash) || !csrf_matches {
        return Ok(None);
    }
    let Some(minutes) = session.cli_idle_minutes else {
        return Ok(Some(session.identity));
    };
    let (tx, current) = active_session(begin(store, TransactionMode::Write).await?, id).await?;
    let Some(mut live) = current else {
        return Ok(None);
    };
    let expires = (tx.now + Duration::minutes(minutes)).trunc_subsecs(6);
    if expires > live.identity.expires_at {
        let (tx, _) = query(
            tx,
            "UPDATE {prefix}sessions SET expires_at=$2 WHERE session_id=$1",
            vec![Parameter::Id(id), Parameter::Time(expires)],
        )
        .await?;
        commit(tx).await?;
        live.identity.expires_at = expires;
    } else {
        commit(tx).await?;
    }
    Ok(Some(live.identity))
}
