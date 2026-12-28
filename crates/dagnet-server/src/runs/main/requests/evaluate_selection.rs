//! A person evaluates a selection against a target's current publication, one page of keys at a time.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::runs::_helpers::requests::viewed_publication::viewed_publication;
use crate::runs::main::requests::selection_page::selection_page;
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
    selection_page::<H>(snapshot_id, keys, query)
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
