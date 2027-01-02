//! The runs listing a page's query asks for: newest first, paged by the last run shown, or the queue.
use crate::api::models::RunsQuery;
use crate::runs::types::{HistoryFilter, RunsListing};
use dagnet_store::store::errors::ControlError;

/// The listing `query` asks for; the queue is neither paged nor filtered by node, and the `before_*` pair goes together.
pub fn runs_listing(query: RunsQuery) -> Result<RunsListing, ControlError> {
    let limit = query.limit.unwrap_or(100);
    let filter = match (
        query.job_key,
        query.parent_run_id,
        query.latest_by.as_deref(),
    ) {
        (None, None, None) => None,
        _ if query.queued || query.node.is_some() => {
            return Err(ControlError::Invalid(
                "Run history filters cannot be combined with queued or node".into(),
            ));
        }
        (Some(job), None, None) => Some(HistoryFilter::Job(job)),
        (None, Some(parent), None) => Some(HistoryFilter::Children(parent)),
        (None, None, Some("job")) => Some(HistoryFilter::LatestJob),
        (None, None, Some("trigger")) => Some(HistoryFilter::LatestTrigger),
        _ => {
            return Err(ControlError::Invalid(
                "Choose one of job_key, parent_run_id, latest_by=job or latest_by=trigger".into(),
            ));
        }
    };
    let newest = |before| match (filter, query.node.as_ref()) {
        (Some(filter), _) => RunsListing::Filtered(filter, limit, before),
        (_, Some(node)) => RunsListing::Selecting(node.clone(), limit, before),
        _ => RunsListing::Newest(limit, before),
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
