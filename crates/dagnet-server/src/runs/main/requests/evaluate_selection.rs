//! A person evaluates a selection against a target's current publication, one page of keys at a time.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::runs::_helpers::requests::viewed_publication::viewed_publication;
use crate::runs::constants::{SELECTION_PAGE_DEFAULT, SELECTION_PAGE_MAX};
use crate::runs::models::{SelectionEvaluation, SelectionProblem, SelectionQuery};
use crate::runs::types::SelectionHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// One page of the keys `query` selects, or why the host refuses its selectors; refused before the first publication.
pub async fn evaluate_selection<A: AccessAction + Send + Sync, H: SelectionHost>(
    store: &ControlStore,
    (host, credentials): (&H, (&AuditContext, Uuid)),
    (scope, query): ((Uuid, &str), &SelectionQuery),
    default_role: DefaultRole,
) -> Result<SelectionEvaluation, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let (snapshot_id, keys) = viewed_publication::<A, H, _, _>(
        store,
        (host, credentials, default_role),
        scope,
        |transaction, current| async move {
            let Some((snapshot_id, publication)) = current else {
                return Ok((transaction, (None, Err(Box::new(no_publication())))));
            };
            let (transaction, keys) = host
                .evaluate(
                    transaction,
                    (scope, &publication),
                    (&query.select, &query.exclude),
                )
                .await?;
            Ok((transaction, (Some(snapshot_id), keys)))
        },
    )
    .await?;
    let keys = match keys {
        Ok(keys) => keys,
        Err(problem) => {
            return Ok(SelectionEvaluation {
                snapshot_id,
                count: 0,
                audits: 0,
                keys: Vec::new(),
                next_offset: None,
                error: Some(*problem),
            });
        }
    };
    let offset = query.offset.unwrap_or(0);
    let limit = query
        .limit
        .unwrap_or(SELECTION_PAGE_DEFAULT)
        .clamp(1, SELECTION_PAGE_MAX);
    let end = offset.saturating_add(limit);
    Ok(SelectionEvaluation {
        snapshot_id,
        count: keys.len() as u64,
        audits: H::AUDIT_KEY_PREFIX.map_or(0, |prefix| {
            keys.iter().filter(|key| key.starts_with(prefix)).count() as u64
        }),
        next_offset: ((end as usize) < keys.len()).then_some(end),
        keys: keys
            .into_iter()
            .skip(offset as usize)
            .take(limit as usize)
            .collect(),
        error: None,
    })
}

fn no_publication() -> SelectionProblem {
    SelectionProblem {
        code: None,
        message: "this target has no publication yet".into(),
        help: None,
        location: None,
        suggestions: Vec::new(),
        refused: None,
    }
}
