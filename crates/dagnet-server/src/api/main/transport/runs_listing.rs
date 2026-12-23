//! The runs listing a page's query asks for: newest first, paged by the last run shown, or the queue.
use crate::api::models::RunsQuery;
use crate::runs::types::RunsListing;
use dagnet_store::store::errors::ControlError;

/// The listing `query` asks for; the queue is neither paged nor filtered by node, and the `before_*` pair goes together.
pub fn runs_listing(query: RunsQuery) -> Result<RunsListing, ControlError> {
    let limit = query.limit.unwrap_or(100);
    let newest = |before| match query.node.clone() {
        Some(node) => RunsListing::Selecting(node, limit, before),
        None => RunsListing::Newest(limit, before),
    };
    match (query.queued, query.before_queued_at, query.before_run_id) {
        (false, Some(queued_at), Some(run_id)) => Ok(newest(Some((queued_at, run_id)))),
        (false, None, None) => Ok(newest(None)),
        (true, None, None) if query.node.is_none() => Ok(RunsListing::Queue(limit)),
        (true, None, None) => Err(ControlError::Invalid(
            "the queue is not filtered by node".into(),
        )),
        (true, ..) => Err(ControlError::Invalid("the queue is not paged".into())),
        _ => Err(ControlError::Invalid(
            "before_queued_at and before_run_id go together".into(),
        )),
    }
}
