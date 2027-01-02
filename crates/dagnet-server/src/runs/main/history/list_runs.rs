use crate::runs::_helpers::state::history::runs_where;
use crate::runs::models::UnreadableRun;
use crate::runs::types::{HistoryFilter, RunsListing};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use uuid::Uuid;
/// Newest first after an optional cursor, optionally only the runs with a row for one node (queueing writes one per selected node), or the queue in claim order with each run's queue state. A row that can't be read is named by a marker rather than left out or failing the listing.
pub async fn list_runs<R: serde::de::DeserializeOwned>(
    transaction: ControlTransaction,
    (location_id, target): (Uuid, &str),
    listing: &RunsListing,
    (fields, kinds): (&'static str, &'static str),
) -> Result<(ControlTransaction, (Vec<R>, Vec<UnreadableRun>)), ControlError> {
    let (limit, before, node) = match listing {
        RunsListing::Newest(limit, before) | RunsListing::Filtered(_, limit, before) => {
            (*limit, *before, None)
        }
        RunsListing::Selecting(node, limit, before) => (*limit, *before, Some(node.clone())),
        RunsListing::Queue(limit) => (*limit, None, None),
    };
    let mut parameters = vec![
        Parameter::Id(location_id),
        Parameter::Text(target.into()),
        Parameter::Integer(i64::from(limit.min(1000))),
    ];
    let filter = match (listing, before) {
        (RunsListing::Queue(_), _) => {
            "AND r.status='queued' AND r.worker_instance IS NULL ORDER BY r.priority DESC, r.queued_at, r.run_id".to_owned()
        }
        (_, before) => {
            let selecting = node.map_or(String::new(), |node| {
                parameters.push(Parameter::Text(node));
                format!("AND EXISTS (SELECT 1 FROM {{prefix}}run_nodes n WHERE n.run_id=r.run_id AND n.node_key=${} AND n.kind IN ({kinds})) ", parameters.len())
            });
            let history = match listing {
                RunsListing::Filtered(HistoryFilter::Job(job), ..) => {
                    parameters.push(Parameter::Text(job.clone()));
                    "AND r.job_key=$4 ".to_owned()
                }
                RunsListing::Filtered(HistoryFilter::Children(parent), ..) => {
                    parameters.push(Parameter::Id(*parent));
                    "AND r.parent_run_id=$4 ".to_owned()
                }
                RunsListing::Filtered(field, ..) => {
                    let key = if matches!(field, HistoryFilter::LatestJob) { "job_key" } else { "trigger_id" };
                    format!("AND r.run_id IN (SELECT run_id FROM (SELECT run_id, ROW_NUMBER() OVER (PARTITION BY {key} ORDER BY queued_at DESC, run_id DESC) AS position_in_group FROM {{prefix}}runs WHERE location_id=$1 AND target=$2 AND {key} IS NOT NULL) ranked WHERE position_in_group=1) ")
                }
                _ => String::new(),
            };
            let after = before.map_or(String::new(), |(queued_at, run_id)| {
                parameters.extend([Parameter::Time(queued_at), Parameter::Id(run_id)]);
                let (time, id) = (parameters.len() - 1, parameters.len());
                format!("AND (r.queued_at<${time} OR (r.queued_at=${time} AND r.run_id<${id})) ")
            });
            format!("{selecting}{history}{after}ORDER BY r.queued_at DESC, r.run_id DESC")
        }
    };
    runs_where(fields, transaction, &filter, parameters).await
}
